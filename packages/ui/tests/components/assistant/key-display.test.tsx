import {
  act,
  fireEvent,
  render,
  screen,
  waitFor,
} from '@testing-library/react'
import {
  afterEach,
  describe,
  expect,
  it,
  vi,
} from 'vitest'

import { KeyDisplay } from '@/components/assistant/key-display'
import { keyLifetime, listenForKeys } from '@/components/assistant/key-input'

const subscribe = vi.hoisted(() => vi.fn())
vi.mock('@/lib/tauri-event-bridge', () => ({ subscribe }))

const rect = { left: 0, top: 100, width: 212, height: 112 }

describe('Mini key display', () => {
  afterEach(() => {
    subscribe.mockReset()
    vi.unstubAllGlobals()
    vi.useRealTimers()
  })

  it.each(['hhkb', 'caption', 'keycaps'] as const)('follows macOS or pins the %s appearance without clearing input', (mode) => {
    const media = Object.assign(new EventTarget(), { matches: false })
    vi.stubGlobal('matchMedia', (query: string) => {
      expect(query).toBe('(prefers-color-scheme: dark)')
      return media
    })
    const display = (appearance?: 'dark' | 'light' | 'system') => (
      <KeyDisplay mouseClicks mode={mode} appearance={appearance} rect={rect} above={false} />
    )
    const { container, rerender } = render(display())
    fireEvent.mouseDown(document.body, { button: 2 })
    fireEvent.keyDown(document.body, { key: 'a', code: 'KeyA' })
    const keys = container.querySelector('.assistant-keys')
    expect(keys).toHaveAttribute('data-appearance', 'light')
    media.matches = true
    act(() => {
      media.dispatchEvent(new Event('change'))
    })
    expect(keys).toHaveAttribute('data-appearance', 'dark')
    rerender(display('light'))
    expect(keys).toHaveAttribute('data-appearance', 'light')
    rerender(display('dark'))
    media.matches = false
    act(() => {
      media.dispatchEvent(new Event('change'))
    })
    expect(keys).toHaveAttribute('data-appearance', 'dark')
    rerender(display('system'))
    expect(keys).toHaveAttribute('data-appearance', 'light')
    expect(keys?.querySelector('[data-mouse-button="right"]')).toBeInTheDocument()
    expect(container).toHaveTextContent(/a/i)
  })

  it('shows only opted-in clicks and clears them independently of the keys', () => {
    vi.useFakeTimers()
    const view = (mouseClicks: boolean) => <KeyDisplay mode="hhkb" mouseClicks={mouseClicks} rect={rect} above={false} />
    const { container, rerender } = render(view(false))
    const click = () => container.querySelector('[data-mouse-button]')
    fireEvent.mouseDown(document.body)
    expect(container).toBeEmptyDOMElement()
    rerender(view(true))
    fireEvent.mouseDown(document.body, { button: 3 })
    expect(click()).toBeNull()
    for (const [button, label] of ['left', 'middle', 'right'].entries()) {
      fireEvent.mouseDown(document.body, { button })
      expect(click()).toHaveAttribute('data-mouse-button', label)
    }
    fireEvent.keyDown(document.body, { key: 'n', code: 'KeyN' })
    expect(click()).toBeInTheDocument()
    act(() => vi.advanceTimersByTime(1000))
    expect(click()).toBeNull()
    expect(container).toHaveTextContent('n')
    act(() => vi.advanceTimersByTime(keyLifetime))
    expect(container).toBeEmptyDOMElement()
  })

  it('requires both switches for external clicks and ignores late events after opt-out', async () => {
    const stop = vi.fn()
    subscribe.mockResolvedValue(stop)
    const view = (globalKeys: boolean, mouseClicks: boolean) => (
      <KeyDisplay mode="caption" globalKeys={globalKeys} mouseClicks={mouseClicks} rect={rect} above />
    )
    const { container, rerender } = render(view(false, true))
    expect(subscribe).not.toHaveBeenCalled()
    rerender(view(true, true))
    await waitFor(() => expect(subscribe).toHaveBeenCalledWith('assistant:global-click', expect.any(Function), 'assistant'))
    const send = subscribe.mock.calls.find(([event]) => event === 'assistant:global-click')![1]
    act(() => send('middle'))
    expect(container.querySelector('[data-mouse-button="middle"]')).toBeInTheDocument()
    rerender(view(true, false))
    act(() => send('left'))
    expect(container).toBeEmptyDOMElement()
    expect(stop).toHaveBeenCalledTimes(2)
  })

  it('only subscribes when opted in and replaces external key feedback without a history', async () => {
    const stop = vi.fn()
    subscribe.mockResolvedValue(stop)
    const display = (globalKeys: boolean) => <KeyDisplay globalKeys={globalKeys} mode="hhkb" rect={rect} above={false} />
    const { container, rerender } = render(display(false))
    expect(subscribe).not.toHaveBeenCalled()
    rerender(display(true))
    await waitFor(() => expect(subscribe).toHaveBeenCalledWith('assistant:global-key', expect.any(Function), 'assistant'))
    const send = subscribe.mock.calls[0]![1]
    act(() => send([0, false, false, false, false]))
    expect(container.textContent).toBe('A')
    expect(container.querySelector('[data-code="KeyA"]')).toHaveAttribute('data-down', 'true')
    act(() => send([60, false, false, true, false]))
    expect(container.textContent).toBe('⇧')
    expect(container.querySelector('[data-code="ShiftRight"]')).toHaveAttribute('data-down', 'true')
    act(() => send([35, false, false, true, true]))
    expect(container.textContent).toBe('⇧ ⌘ P')
    act(() => send([999, false, false, false, false]))
    expect(container).toBeEmptyDOMElement()
    rerender(display(false))
    expect(stop).toHaveBeenCalledOnce()
    act(() => send([0, false, false, false, false]))
    expect(container).toBeEmptyDOMElement()
  })

  it('lights each global Pinyin key before candidate selection without accumulating text', async () => {
    subscribe.mockResolvedValue(vi.fn())
    const { container } = render(<KeyDisplay globalKeys mode="hhkb" rect={rect} above={false} />)
    await waitFor(() => expect(subscribe).toHaveBeenCalledOnce())
    const send = subscribe.mock.calls[0]![1]
    const sequence = [
      [45, 'KeyN', 'N'], [34, 'KeyI', 'I'], [51, 'Backspace', '⌫'],
      [34, 'KeyI', 'I'], [18, 'Digit1', '1'], [49, 'Space', '␣'],
    ] as const
    for (const [position, code, label] of sequence) {
      act(() => send([position, false, false, false, false]))
      const down = container.querySelectorAll<HTMLElement>('[data-down=true]')
      expect(Array.from(down, key => key.dataset.code)).toEqual([code])
      expect(container.textContent).toBe(label)
    }
  })

  it('uses 60 blank US keycaps and highlights the HHKB arrow layer', () => {
    vi.useFakeTimers()
    const { container } = render(<KeyDisplay mode="hhkb" rect={rect} above={false} />)
    const down = () => Array.from(container.querySelectorAll<HTMLElement>('[data-down=true]'), k => k.dataset.code)
    for (const [arrow, code] of [['Up', 'BracketLeft'], ['Left', 'Semicolon'], ['Down', 'Slash'], ['Right', 'Quote']]) {
      fireEvent.keyDown(document.body, { key: `Arrow${arrow}`, code: `Arrow${arrow}` })
      expect(down()).toEqual([code, 'Fn'])
    }
    const rows = Array.from(container.querySelectorAll('.assistant-hhkb-row'), row => row.querySelectorAll('[data-code]'))
    expect(rows.map(row => row.length)).toEqual([15, 14, 13, 13, 5])
    expect(rows[2]![0]).toHaveAttribute('data-code', 'ControlLeft')
    expect(rows[1]![13]).toHaveAttribute('data-code', 'Backspace')
    fireEvent.keyDown(document.body, { key: 'p', code: 'KeyP', shiftKey: true, metaKey: true })
    expect(down()).toEqual(['KeyP', 'ShiftLeft', 'MetaLeft'])
    expect(container.querySelector('.assistant-hhkb')?.textContent).toBe('')
    expect(container.querySelector('.assistant-keys-caption')).toHaveTextContent('⇧ ⌘ P')
    act(() => vi.advanceTimersByTime(200))
    expect(down()).toEqual([])
    act(() => vi.advanceTimersByTime(keyLifetime))
    expect(container).toBeEmptyDOMElement()
  })

  it('limits the keycap row and drops the display on window blur', () => {
    const { container } = render(<KeyDisplay mode="keycaps" rect={rect} above={false} />)
    for (const key of 'abcdef') {
      fireEvent.keyDown(document.body, { key })
    }
    expect(container.textContent).toBe('BCDEF')
    fireEvent.blur(document.defaultView!)
    expect(container).toBeEmptyDOMElement()
  })

  it('shows committed input once without mirroring pre-existing or pasted text', () => {
    render(<><input defaultValue="existing" /><KeyDisplay mode="caption" rect={rect} above={false} /></>)
    const field = screen.getByRole('textbox')
    fireEvent.keyDown(field, { key: 'a', code: 'KeyA' })
    fireEvent.input(field, { data: 'a', inputType: 'insertText' })
    fireEvent.compositionStart(field)
    fireEvent.input(field, { data: 'ni', inputType: 'insertCompositionText', isComposing: true })
    fireEvent.compositionEnd(field, { data: '你好' })
    fireEvent.input(field, { data: '你好', inputType: 'insertText' })
    fireEvent.input(field, { data: 'clipboard', inputType: 'insertFromPaste' })
    expect(screen.getByText('a你好')).toBeInTheDocument()
    fireEvent.keyDown(field, { key: 'Backspace', code: 'Backspace' })
    expect(screen.getByText('a你')).toBeInTheDocument()
    expect(screen.queryByText(/existing|ni|clipboard/)).toBeNull()
  })

  it('lights physical keys throughout Pinyin composition and commits the selected text once', () => {
    vi.useFakeTimers()
    const { container } = render(<><input /><KeyDisplay mode="hhkb" rect={rect} above={false} /></>)
    const field = screen.getByRole('textbox')
    const down = () => container.querySelector<HTMLElement>('[data-down=true]')?.dataset.code
    fireEvent.input(field, { data: 'a', inputType: 'insertText' })
    // The first keydown can precede compositionstart.
    fireEvent.keyDown(field, { key: 'n', code: 'KeyN' })
    fireEvent.compositionStart(field)
    expect(down()).toBe('KeyN')
    fireEvent.keyDown(field, { key: 'Process', code: 'KeyI', isComposing: true, keyCode: 229 })
    fireEvent.input(field, { data: 'ni', inputType: 'insertCompositionText', isComposing: true })
    expect(down()).toBe('KeyI')
    expect(container.textContent).toBe('I')
    fireEvent.keyDown(field, { key: 'Backspace', code: 'Backspace' })
    expect(down()).toBe('Backspace')
    fireEvent.keyDown(field, { key: 'i', code: 'KeyI', isComposing: true })
    fireEvent.keyDown(field, { key: 'Process', code: 'Space', isComposing: true })
    expect(down()).toBe('Space')
    fireEvent.compositionEnd(field, { data: '你' })
    fireEvent.input(field, { data: '你', inputType: 'insertText' })
    expect(container.textContent).toBe('a你')
    expect(down()).toBe('Space')
    act(() => vi.advanceTimersByTime(200))
    expect(down()).toBeUndefined()
  })

  it('handles the first IME process key and never forwards uncommitted text', () => {
    const send = vi.fn()
    const stop = listenForKeys(send)
    try {
      fireEvent.keyDown(document.body, { key: 'Process', code: 'KeyN', keyCode: 229 })
      fireEvent.compositionStart(document.body)
      fireEvent.input(document.body, { data: 'ni', inputType: 'insertCompositionText', isComposing: true })
      fireEvent.keyDown(document.body, { key: 'Unidentified', isComposing: true })
      fireEvent.compositionEnd(document.body, { data: '' })
      expect(send).toHaveBeenCalledOnce()
      expect(send).toHaveBeenCalledWith(expect.objectContaining({ codes: ['KeyN'], labels: ['N'] }))
      expect(send.mock.calls[0]![0].text).toBeUndefined()
    } finally {
      stop()
    }
  })

  it('skips private fields and stops observing when disabled', () => {
    const send = vi.fn()
    const stop = listenForKeys(send)
    const { container } = render(
      <>
        <input type="password" />
        <input autoComplete="one-time-code" />
        <input autoComplete="section-red one-time-code" />
        <input autoComplete={'section-blue billing\tCC-number'} />
        <textarea data-private />
      </>,
    )
    for (const field of container.children) {
      fireEvent.keyDown(field, { key: 'a', code: 'KeyA' })
      fireEvent.input(field, { data: 'a', inputType: 'insertText' })
      fireEvent.compositionStart(field)
      fireEvent.keyDown(field, { key: 'Process', code: 'KeyN', isComposing: true })
      fireEvent.compositionEnd(field, { data: '你好' })
    }
    stop()
    fireEvent.keyDown(document.body, { key: 'b' })
    expect(send).not.toHaveBeenCalled()
  })
})
