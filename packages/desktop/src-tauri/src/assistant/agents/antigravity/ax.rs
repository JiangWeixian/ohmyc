//! Read the Hub's own accessibility tree. Loopback URLs are identifiers only:
//! never navigate to them, send keystrokes, or start the app.
use std::path::PathBuf;
use std::ptr::NonNull;
use std::time::{Duration, Instant};

use objc2_application_services::{AXError, AXIsProcessTrusted, AXUIElement};
use objc2_core_foundation::{CFArray, CFBoolean, CFRetained, CFString, CFType, CFURL};
use ohmyc_core::assistant::JumpOutcome;
use tauri::Url;

use super::uuid;
use crate::assistant::jump::{activate_app, frontmost_pid};

type Element = CFRetained<AXUIElement>;

fn attr(el: &AXUIElement, name: &str) -> Option<CFRetained<CFType>> {
    let mut value = std::ptr::null();
    // SAFETY: the out pointer is valid for this call. A successful Copy owns +1.
    let error = unsafe { el.copy_attribute_value(&CFString::from_str(name), NonNull::from(&mut value)) };
    if error != AXError::Success {
        return None;
    }
    let ptr = NonNull::new(value.cast_mut())?;
    Some(unsafe { CFRetained::from_raw(ptr) })
}

fn elements(el: &AXUIElement, name: &str) -> Vec<Element> {
    let Some(array) = attr(el, name).and_then(|v| v.downcast::<CFArray>().ok()) else {
        return vec![];
    };
    // SAFETY: AXWindows and AXChildren contain CF objects. Check each element's type.
    unsafe { array.cast_unchecked::<CFType>() }
        .iter()
        .filter_map(|x| x.downcast().ok())
        .collect()
}

fn text(el: &AXUIElement, name: &str) -> Option<String> {
    let value = attr(el, name)?;
    if let Some(url) = value.downcast_ref::<CFURL>() {
        return Some(url.string().to_string());
    }
    value.downcast_ref::<CFString>().map(ToString::to_string)
}

fn label(el: &AXUIElement) -> String {
    text(el, "AXDescription")
        .filter(|s| !s.is_empty())
        .or_else(|| text(el, "AXTitle"))
        .unwrap_or_default()
}

fn url(el: &AXUIElement) -> Option<Url> {
    let raw = text(el, "AXURL")
        .or_else(|| text(el, "AXDocument"))
        .or_else(|| match text(el, "AXRole")?.as_str() {
            "AXLink" => text(el, "AXValue"),
            _ => None,
        })?;
    if raw.starts_with("127.0.0.1:") {
        Url::parse(&format!("http://{raw}")).ok()
    } else {
        Url::parse(&raw).ok()
    }
}

fn press(el: &AXUIElement) -> bool {
    // SAFETY: live AX reference, constant action string.
    unsafe { el.perform_action(&CFString::from_str("AXPress")) == AXError::Success }
}

fn set_true(el: &AXUIElement, key: &str) -> bool {
    // SAFETY: AXFocused and AXManualAccessibility have CFBoolean values.
    unsafe { el.set_attribute_value(&CFString::from_str(key), CFBoolean::new(true)) == AXError::Success }
}

fn unique<T>(mut items: impl Iterator<Item = T>) -> Option<T> {
    let item = items.next()?;
    items.next().is_none().then_some(item)
}

const MAX_NODES: usize = 1800;
const MAX_DEPTH: usize = 32;
const WALK_TIMEOUT: Duration = Duration::from_secs(2);

// Bound the traversal and skip nested browsers, message text and tool transcripts.
fn walk(root: &Element, mut descend: impl FnMut(&Element, &str) -> bool) -> Option<()> {
    let mut stack = vec![(root.clone(), 0)];
    let start = Instant::now();
    for _ in 0..MAX_NODES {
        let Some((el, depth)) = stack.pop() else {
            return Some(());
        };
        if start.elapsed() > WALK_TIMEOUT || depth > MAX_DEPTH {
            return None;
        }
        let role = text(&el, "AXRole")?;
        if descend(&el, &role)
            && matches!(
                role.as_str(),
                "AXWindow"
                    | "AXGroup"
                    | "AXSplitGroup"
                    | "AXScrollArea"
                    | "AXWebArea"
                    | "AXHeading"
                    | "AXList"
                    | "AXListItem"
                    | "AXRow"
                    | "AXToolbar"
                    | "AXGenericElement"
            )
        {
            stack.extend(elements(&el, "AXChildren").into_iter().rev().map(|e| (e, depth + 1)));
        }
    }
    None
}

#[derive(Debug, PartialEq, Eq)]
struct Route {
    scheme: String,
    port: u16,
    ids: Vec<String>,
    focused: Option<String>,
}

fn is_hub_url(url: &Url) -> bool {
    matches!(url.scheme(), "http" | "https")
        && url.host_str() == Some("127.0.0.1")
        && url.port().is_some()
        && url.username().is_empty()
        && url.password().is_none()
        && url.fragment().is_none()
}

impl Route {
    fn parse(url: &Url) -> Option<Self> {
        if !is_hub_url(url) {
            return None;
        }
        let port = url.port()?;
        let ids = match url.path() {
            "/" => vec![],
            path => path
                .strip_prefix("/c/")?
                .replace("%2B", "+")
                .split('+')
                .map(str::to_owned)
                .collect(),
        };
        if ids.len() > 2 || ids.iter().any(|s| !uuid(s)) || (ids.len() == 2 && ids[0] == ids[1]) {
            return None;
        }
        let mut focus = url
            .query_pairs()
            .filter(|(key, _)| key == "focused")
            .map(|(_, id)| id.into_owned());
        let focused = focus.next();
        if focus.next().is_some()
            || (ids.len() == 2 && focused.is_none())
            || focused.as_ref().is_some_and(|id| !ids.contains(id))
        {
            return None;
        }
        Some(Self {
            scheme: url.scheme().to_owned(),
            port,
            ids,
            focused,
        })
    }

    fn contains(&self, id: &str) -> bool {
        self.ids.iter().any(|s| s == id)
    }

    fn landed(&self, before: &Route, id: &str) -> bool {
        self.scheme == before.scheme
            && self.port == before.port
            && self.contains(id)
            && if before.ids.len() == 2 {
                self.ids == before.ids && self.focused.as_deref() == Some(id)
            } else {
                self.ids.len() == 1
            }
    }

    fn same_host(&self, link: &Url) -> bool {
        is_hub_url(link) && link.scheme() == self.scheme && link.port() == Some(self.port)
    }

    fn target_link(&self, link: &Url, id: &str) -> bool {
        self.same_host(link) && link.query().is_none() && link.path().strip_prefix("/c/") == Some(id)
    }

    fn split_index(&self, layout: &serde_json::Value, id: &str) -> Option<usize> {
        let root = &layout["rootNode"];
        let children = root["children"].as_array()?;
        if self.ids.len() != 2
            || root["type"] != "split"
            || root["direction"] != "horizontal"
            || children.len() != 2
            || !children
                .iter()
                .zip(&self.ids)
                .all(|(p, id)| p["type"] == "pane" && p["cascadeId"].as_str() == Some(id))
        {
            return None;
        }
        let focused = unique(
            children
                .iter()
                .filter(|p| p["id"].is_string() && p["id"] == layout["focusedPaneId"]),
        )?;
        if focused["cascadeId"].as_str() != self.focused.as_deref() {
            return None;
        }
        self.ids.iter().position(|s| s == id)
    }
}

struct Hub {
    window: Element,
    doc: Element,
    route: Route,
}

fn window_hubs(window: Element) -> Option<Vec<Hub>> {
    let mut docs = Vec::new();
    walk(&window, |el, role| {
        if role != "AXWebArea" {
            return true;
        }
        if let Some(route) = url(el).as_ref().and_then(Route::parse) {
            docs.push(Hub {
                window: window.clone(),
                doc: el.clone(),
                route,
            })
        }
        false
    })?;
    Some(docs)
}

fn open_hub(app: &AXUIElement, target: &str) -> Option<Hub> {
    select_hub(elements(app, "AXWindows").into_iter().map(window_hubs), target)
}

fn select_hub(windows: impl IntoIterator<Item = Option<Vec<Hub>>>, target: &str) -> Option<Hub> {
    let mut hubs = Vec::new();
    for docs in windows {
        // Electron also exposes auxiliary windows without a Hub document.
        // A failed traversal or multiple Hub documents is still ambiguous.
        let docs = docs?;
        if docs.len() > 1 {
            return None;
        }
        hubs.extend(docs);
    }
    if hubs.len() == 1 {
        return hubs.pop();
    }
    // With multiple windows only focus the one already showing the requested ID.
    unique(hubs.into_iter().filter(|h| h.route.contains(target)))
}

fn front(app: &AXUIElement, pid: i32, window: &Element) -> bool {
    frontmost_pid() == Some(pid)
        && attr(app, "AXFocusedWindow")
            .and_then(|v| v.downcast::<AXUIElement>().ok())
            .as_ref()
            == Some(window)
}

fn retry<T>(mut read: impl FnMut() -> Option<T>) -> Option<T> {
    let until = Instant::now() + Duration::from_millis(1250);
    loop {
        if let Some(result) = read() {
            return Some(result);
        }
        if Instant::now() >= until {
            return None;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn wait_for(mut condition: impl FnMut() -> bool) -> bool {
    retry(|| condition().then_some(())).is_some()
}

fn panes(doc: &Element) -> Option<Vec<Element>> {
    let mut inputs = Vec::new();
    walk(doc, |el, role| {
        if role == "AXTextArea" && label(el) == "Message input" {
            inputs.push(el.clone());
        }
        !matches!(role, "AXList" | "AXHeading") && (role != "AXWebArea" || el == doc)
    })?;
    (inputs.len() == 2).then_some(inputs)
}

fn split_input(hub: &Hub, id: &str) -> Option<Element> {
    // Only the verified two-pane, left-to-right layout. Never guess from titles.
    if !hub.route.contains(id) {
        return None;
    }
    let path =
        PathBuf::from(std::env::var_os("HOME")?).join("Library/Application Support/Antigravity/app_storage.json");
    let storage: serde_json::Value = serde_json::from_slice(&std::fs::read(path).ok()?).ok()?;
    let key = format!("antigravity-multi-conversation-layout-v3-{}", hub.route.ids.join("+"));
    let layout: serde_json::Value = serde_json::from_str(storage.get(key)?.as_str()?).ok()?;
    let index = hub.route.split_index(&layout, id)?;
    panes(&hub.doc)?.get(index).cloned()
}

fn sidebar(doc: &Element) -> Option<(Option<Element>, Option<Element>)> {
    find_sidebar(
        doc.clone(),
        |el| text(el, "AXRole"),
        |el| label(el),
        |el| elements(el, "AXChildren"),
    )
}

// Check every peer at the first sidebar level. The transcript beside it can
// exceed the traversal budget even when the Hub has one unambiguous sidebar.
fn find_sidebar<T>(
    doc: T,
    role: impl Fn(&T) -> Option<String>,
    label: impl Fn(&T) -> String,
    children: impl Fn(&T) -> Vec<T>,
) -> Option<(Option<T>, Option<T>)> {
    let start = Instant::now();
    let mut remaining = MAX_NODES - 1;
    let mut parents = vec![doc];
    let mut toggles = vec![];
    for _ in 0..MAX_DEPTH {
        let mut level = vec![];
        for parent in parents.drain(..) {
            if start.elapsed() > WALK_TIMEOUT {
                return None;
            }
            let items = children(&parent);
            remaining = remaining.checked_sub(items.len())?;
            level.extend(items);
        }
        let mut side = None;
        for el in level {
            if start.elapsed() > WALK_TIMEOUT {
                return None;
            }
            match role(&el)?.as_str() {
                "AXGroup" if label(&el) == "Sidebar" => {
                    if side.replace(el).is_some() {
                        return None;
                    }
                }
                "AXButton" if label(&el) == "Toggle Sidebar" => toggles.push(el),
                "AXGroup" | "AXSplitGroup" | "AXScrollArea" | "AXToolbar" | "AXGenericElement" | "AXListItem"
                | "AXRow" => parents.push(el),
                _ => {}
            }
        }
        if side.is_some() || parents.is_empty() {
            return Some((side, unique(toggles.into_iter())));
        }
    }
    None
}

#[derive(Default)]
struct Section {
    hits: Vec<Element>,
    project_toggle: Option<Element>,
    more: Option<Element>,
    less: Option<Element>,
}

fn section(side: &Element, route: &Route, id: &str, project: Option<&str>) -> Option<Section> {
    let mut result = Section::default();
    let mut heading = None;
    let mut within = false;
    let mut empty = false;
    let mut matches = 0;
    walk(side, |el, role| {
        match role {
            "AXWebArea" => return false,
            "AXHeading" => {
                within = false;
                heading = unique(
                    elements(el, "AXChildren")
                        .into_iter()
                        .filter(|e| text(e, "AXRole").as_deref() == Some("AXButton")),
                );
                return false;
            }
            "AXLink" => {
                let Some(link) = url(el).filter(|u| route.same_host(u)) else {
                    return false;
                };
                if link.path() == "/" {
                    within = project.is_some_and(|p| link.query_pairs().any(|(k, v)| k == "project" && v == p));
                    if within {
                        matches += 1;
                        result.project_toggle = heading.take();
                        empty = true;
                    }
                } else if link.path().starts_with("/c/") {
                    if within {
                        empty = false
                    }
                    if route.target_link(&link, id) {
                        result.hits.push(el.clone())
                    }
                }
            }
            "AXButton" if within => {
                let name = label(el);
                if name == "Show Less" {
                    result.less = Some(el.clone())
                }
                if name
                    .strip_prefix("Show ")
                    .and_then(|n| n.strip_suffix(" More"))
                    .is_some_and(|n| n.parse::<u32>().is_ok())
                {
                    result.more = Some(el.clone());
                }
            }
            _ => {}
        }
        true
    })?;
    if !empty {
        result.project_toggle = None
    }
    if matches > 1 {
        return None;
    }
    Some(result)
}

fn navigate(hub: &Hub, id: &str, project: Option<&str>, active: impl Fn() -> bool) -> bool {
    let Some((side, toggle)) = sidebar(&hub.doc) else {
        return false;
    };
    let mut restore = Vec::new();
    let reveal = |button: &Element| {
        (active() && url(&hub.doc).and_then(|u| Route::parse(&u)).as_ref() == Some(&hub.route) && press(button))
            .then_some(())
    };
    let attempt = || -> Option<bool> {
        let side = match side {
            Some(side) => side,
            None => {
                let toggle = toggle?;
                reveal(&toggle)?;
                restore.push(toggle);
                retry(|| sidebar(&hub.doc)?.0)?
            }
        };
        let mut state = section(&side, &hub.route, id, project)?;
        if state.hits.is_empty() {
            if let Some(toggle) = state.project_toggle {
                reveal(&toggle)?;
                restore.push(toggle);
                state = retry(|| {
                    section(&side, &hub.route, id, project).filter(|s| !s.hits.is_empty() || s.more.is_some())
                })?;
            }
        }
        if state.hits.is_empty() {
            if let Some(more) = state.more {
                reveal(&more)?;
                state = retry(|| section(&side, &hub.route, id, project).filter(|s| s.less.is_some()))?;
                restore.push(state.less?);
            }
        }
        let link = unique(state.hits.into_iter())?;
        if !active() || url(&hub.doc).and_then(|u| Route::parse(&u))? != hub.route {
            return None;
        }
        let target = url(&link)?;
        Some(hub.route.target_link(&target, id) && press(&link))
    };
    let clicked = attempt().unwrap_or(false);
    if clicked {
        wait_for(|| {
            url(&hub.doc)
                .and_then(|u| Route::parse(&u))
                .is_some_and(|r| r.landed(&hub.route, id))
        });
    }
    for button in restore.into_iter().rev() {
        if active() {
            press(&button);
        }
    }
    clicked
}

fn switch_app_only(
    pid: i32,
    activate: impl FnOnce(i32) -> bool,
    mut frontmost: impl FnMut() -> Option<i32>,
) -> JumpOutcome {
    if activate(pid) && wait_for(|| frontmost() == Some(pid)) {
        JumpOutcome::Unconfirmed {
            reason: "Switched to app only. Enable Accessibility for chats.".into(),
        }
    } else {
        JumpOutcome::Unavailable {
            reason: "Could not bring Antigravity to the front".into(),
        }
    }
}

pub(super) fn jump(pid: i32, id: &str, project: Option<&str>) -> JumpOutcome {
    let unavailable = |reason: &str| JumpOutcome::Unavailable { reason: reason.into() };
    // SAFETY: no permission prompt or system setting change. Only the running Hub PID.
    if !unsafe { AXIsProcessTrusted() } {
        return switch_app_only(pid, activate_app, frontmost_pid);
    }
    let app = unsafe { AXUIElement::new_application(pid) };
    unsafe { app.set_messaging_timeout(0.4) };
    set_true(&app, "AXManualAccessibility");
    // Enabling Electron accessibility may populate the tree asynchronously.
    let Some(hub) = retry(|| open_hub(&app, id)) else {
        return unavailable("Could not identify one Antigravity window");
    };
    let split = hub.route.ids.len() == 2;
    let input = if split {
        let Some(input) = split_input(&hub, id) else {
            return unavailable("Could not identify the Antigravity pane");
        };
        Some(input)
    } else {
        None
    };
    let active = || front(&app, pid, &hub.window);
    if !active() {
        activate_app(pid);
        unsafe { hub.window.perform_action(&CFString::from_str("AXRaise")) };
        if !wait_for(active) {
            return unavailable("Could not focus the Antigravity window");
        }
    }
    let current = || url(&hub.doc).and_then(|u| Route::parse(&u));
    if !active() || current().as_ref() != Some(&hub.route) {
        return unavailable("The Antigravity window changed");
    }
    let acted = match &input {
        Some(input) => set_true(input, "AXFocused"),
        None => hub.route.contains(id) || navigate(&hub, id, project, active),
    };
    if acted
        && wait_for(|| {
            active()
                && current().is_some_and(|r| r.landed(&hub.route, id))
                && input.as_ref().is_none_or(|el| {
                    attr(el, "AXFocused").is_some_and(|v| v.downcast_ref::<CFBoolean>().is_some_and(CFBoolean::value))
                })
        })
    {
        JumpOutcome::Confirmed
    } else {
        JumpOutcome::Unconfirmed {
            reason: "Could not verify the Antigravity conversation".into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const A: &str = "52e87c55-a3d1-4d18-85f5-01b101021042";
    const B: &str = "669a43b6-4645-4875-8f99-7e0b94043bee";
    fn route(path: &str) -> Option<Route> {
        Route::parse(&Url::parse(&format!("http://127.0.0.1:62347/{path}")).unwrap())
    }

    #[test]
    fn without_accessibility_only_a_verified_app_switch_is_reported() {
        let mut foreground = [41, 42].into_iter();
        let result = switch_app_only(42, |pid| pid == 42, || foreground.next());
        assert!(matches!(result, JumpOutcome::Unconfirmed { reason } if reason.contains("app only")));
        assert_eq!(foreground.next(), None);
        let rejected = switch_app_only(42, |_| false, || Some(42));
        assert!(matches!(rejected, JumpOutcome::Unavailable { .. }));
    }

    fn sidebar_fixture(peers: &[&'static str]) -> Option<(Option<&'static str>, Option<&'static str>)> {
        find_sidebar(
            "document",
            |node| match *node {
                "browser" => Some("AXWebArea".into()),
                "Toggle Sidebar" => Some("AXButton".into()),
                "unreadable" => None,
                _ => Some("AXGroup".into()),
            },
            |node| node.to_string(),
            |node| match *node {
                "document" => vec!["shell"],
                "shell" => peers.to_vec(),
                "browser" => vec!["Sidebar"],
                "wide" => vec!["row"; MAX_NODES + 1],
                "deep" => vec!["deep"],
                _ => vec![],
            },
        )
    }

    #[test]
    fn sidebar_checks_all_peers_without_walking_the_transcript() {
        let target = Some((Some("Sidebar"), None));
        assert_eq!(sidebar_fixture(&["Sidebar", "wide"]), target);
        assert_eq!(sidebar_fixture(&["deep", "Sidebar"]), target);
        assert_eq!(sidebar_fixture(&["Sidebar", "wide", "Sidebar"]), None);
        assert_eq!(sidebar_fixture(&["Sidebar", "unreadable"]), None);
        assert_eq!(sidebar_fixture(&["wide"]), None);
        assert_eq!(sidebar_fixture(&["deep"]), None);
    }

    #[test]
    fn collapsed_sidebar_ignores_nested_browsers_and_requires_one_toggle() {
        assert_eq!(
            sidebar_fixture(&["browser", "Toggle Sidebar"]),
            Some((None, Some("Toggle Sidebar")))
        );
        assert_eq!(
            sidebar_fixture(&["Toggle Sidebar", "Toggle Sidebar"]),
            Some((None, None))
        );
    }

    #[test]
    fn auxiliary_windows_do_not_hide_the_hub_or_resolve_ambiguous_targets() {
        // Local opaque handles only. Selection must not access the live UI.
        let el = unsafe { AXUIElement::new_application(std::process::id() as i32) };
        let page = |id: &str| Hub {
            window: el.clone(),
            doc: el.clone(),
            route: route(&format!("c/{id}")).unwrap(),
        };
        let window = |id: &str| Some(vec![page(id)]);
        let auxiliary = || Some(vec![]);
        let found = select_hub([auxiliary(), window(A), auxiliary()], A).unwrap();
        assert!(found.route.contains(A));
        let found = select_hub([window(A), auxiliary(), window(B)], B).unwrap();
        assert!(found.route.contains(B));
        assert!(select_hub([auxiliary(), auxiliary()], A).is_none());
        assert!(select_hub([window(A), window(A)], A).is_none());
        assert!(select_hub([window(A), window(B)], "missing").is_none());
        assert!(select_hub([window(A), None], A).is_none());
        assert!(select_hub([Some(vec![page(A), page(B)]), window(A)], A).is_none());
    }

    #[test]
    fn https_hub_requires_same_origin_for_link_and_landing() {
        let hub = |path: &str| Url::parse(&format!("https://127.0.0.1:62347/{path}")).unwrap();
        let before = Route::parse(&hub(&format!("c/{A}?project=p&tab=chat"))).unwrap();
        let link = hub(&format!("c/{B}"));
        assert!(before.target_link(&link, B));
        assert!(Route::parse(&link).unwrap().landed(&before, B));

        let http = Url::parse(&format!("http://127.0.0.1:62347/c/{B}")).unwrap();
        assert!(!before.target_link(&http, B));
        assert!(!Route::parse(&http).unwrap().landed(&before, B));
        for other in [
            format!("https://127.0.0.1:62348/c/{B}"),
            format!("https://example.org:62347/c/{B}"),
            format!("https://127.0.0.1:62347/c/{B}#fragment"),
            format!("ftp://127.0.0.1:62347/c/{B}"),
        ] {
            let url = Url::parse(&other).unwrap();
            assert!(!before.target_link(&url, B));
            assert!(!Route::parse(&url).is_some_and(|r| r.landed(&before, B)));
        }
    }

    #[test]
    fn same_project_needs_an_exact_unique_link_and_verified_landing() {
        let before = route(&format!("c/{A}?project=p")).unwrap();
        let after = route(&format!("c/{B}?project=p&tab=chat")).unwrap();
        assert!(!before.landed(&before, B));
        assert!(after.landed(&before, B));
        assert!(before.landed(&after, A));
        let good = Url::parse(&format!("http://127.0.0.1:62347/c/{B}")).unwrap();
        assert!(before.target_link(&good, B));
        assert!(!before.target_link(&good, A));
        assert!(unique([&good, &good].into_iter()).is_none());
        for bad in [
            format!("http://127.0.0.1:62348/c/{B}"),
            format!("http://other:62347/c/{B}"),
            format!("http://127.0.0.1:62347/c/{B}/next"),
            format!("http://127.0.0.1:62347/c/{B}?focused={A}"),
        ] {
            let url = Url::parse(&bad).unwrap();
            assert!(!before.target_link(&url, B));
            assert!(!Route::parse(&url).is_some_and(|r| r.landed(&before, B)));
        }
    }

    #[test]
    fn split_requires_matching_layout_focus_and_both_members() {
        let before = route(&format!("c/{A}%2B{B}?focused={A}")).unwrap();
        let after = route(&format!("c/{A}+{B}?focused={B}")).unwrap();
        let mut layout = json!({"focusedPaneId":"one","rootNode":{"type":"split","direction":"horizontal",
            "children":[{"type":"pane","id":"one","cascadeId":A},{"type":"pane","id":"two","cascadeId":B}]}});
        assert_eq!(before.split_index(&layout, B), Some(1));
        assert_eq!(after.split_index(&layout, A), None);
        assert!(!before.landed(&before, B));
        assert!(after.landed(&before, B));
        assert!(!route(&format!("c/{B}")).unwrap().landed(&before, B));
        assert!(route(&format!("c/{A}+{A}?focused={A}")).is_none());
        assert!(route(&format!("c/{A}+{B}")).is_none());
        assert!(route(&format!("c/{A}+{B}?focused={A}&focused={B}")).is_none());
        layout["rootNode"]["direction"] = json!("vertical");
        assert_eq!(before.split_index(&layout, B), None);
        layout["rootNode"]["direction"] = json!("horizontal");
        layout["rootNode"]["children"].as_array_mut().unwrap().reverse();
        assert_eq!(before.split_index(&layout, B), None);
    }
}
