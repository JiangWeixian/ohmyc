----------------------- MODULE AssistantReceipts -----------------------
EXTENDS Naturals

\* One open parent. A hook client has only a main turn. Antigravity also
\* has one btw conversation, with its own turn ordering and receipt key.
VARIABLES agent, latest, viewed, approval, click, saved, acknowledged
Lanes == IF agent = "hook" THEN {"main"} ELSE {"main", "btw"}
Turns == 1..2
StartAt(n) == 10 * n
EndAt(c, n) == StartAt(n) + (IF c = "main" THEN 2 ELSE 3)
Empty == [c \in Lanes |-> [id |-> 0, phase |-> "none"]]
Zero == [c \in Lanes |-> 0]
NoClick == [lane |-> "none", id |-> 0]

Init ==
    /\ agent \in {"hook", "antigravity"}
    /\ latest = Empty
    /\ viewed = Zero
    /\ approval = FALSE
    /\ click = NoClick
    /\ saved = [stopped |-> FALSE, receipts |-> Zero]
    /\ acknowledged = {}

\* advance_viewed stores a high-water mark. The independent history keeps
\* every turn covered by an authorized read, even across clean restarts.
Advance(c, n) ==
    viewed' = [viewed EXCEPT ![c] = IF n > @ THEN n ELSE @]
Authorize(c, n) ==
    acknowledged' = acknowledged \cup {<<c, i>> : i \in 1..n}

AcknowledgedBy(c, id, at) ==
    /\ latest[c].phase = "finished"
    /\ latest[c].id # id
    /\ StartAt(latest[c].id) < at
    /\ EndAt(c, latest[c].id) < at

\* apply_turn accepts a finish even if the start was missed. A late start
\* cannot replace a finish. Only a verified Antigravity start implies a read.
Turn(c, n, phase) ==
    LET old == latest[c] IN
    /\ ~saved.stopped
    /\ (n > old.id \/ (n = old.id /\ old.phase = "running" /\ phase = "finished"))
    /\ latest' = [latest EXCEPT ![c] = [id |-> n, phase |-> phase]]
    /\ IF agent = "antigravity" /\ phase = "running" /\ AcknowledgedBy(c, n, StartAt(n))
       THEN Advance(c, old.id)
       ELSE UNCHANGED viewed
    \* In this clock, an accepted second start always follows turn one's end.
    /\ IF agent = "antigravity" /\ phase = "running" /\ old.phase = "finished"
       THEN Authorize(c, old.id)
       ELSE UNCHANGED acknowledged
    /\ UNCHANGED <<agent, approval, click, saved>>

\* PromptSubmitted has no effect on work. Sample each side of the start
\* and finish boundaries, including a replay with the same turn identity.
Submit(id, at) ==
    LET old == latest["main"] IN
    /\ ~saved.stopped
    /\ agent = "hook"
    /\ IF AcknowledgedBy("main", id, at)
       THEN Advance("main", old.id)
       ELSE UNCHANGED viewed
    /\ IF old.phase = "finished" /\ id # old.id /\ at > EndAt("main", old.id)
       THEN Authorize("main", old.id)
       ELSE UNCHANGED acknowledged
    /\ UNCHANGED <<agent, latest, approval, click, saved>>

\* AssistantStore.status and snapshot, followed by the two Mini filters.
Working == \E c \in Lanes : latest[c].phase = "running"
Candidates == {c \in Lanes : latest[c].phase = "finished" /\ viewed[c] < latest[c].id}
Time(c) == EndAt(c, latest[c].id)
Panel == IF approval \/ Candidates = {} THEN "none"
         ELSE CHOOSE c \in Candidates : \A d \in Candidates : Time(c) >= Time(d)
Status == IF approval THEN "needsApproval" ELSE IF Panel # "none" THEN "reply"
          ELSE IF Working THEN "working" ELSE "recent"
Concurrent == Panel # "none" /\ "btw" \in Lanes /\ latest["btw"].id # 0 /\ Working
Bell == Panel # "none"
Waveform == Status \in {"working", "needsApproval"} \/ Bell \/ Concurrent
WaveformWorking == Status = "working" \/ Concurrent
TaskTarget == IF Concurrent THEN "none" ELSE Panel

\* A manual read may race a jump that confirms later. The main turn history
\* retains both IDs. Only the latest side turn is still addressable.
Mark ==
    /\ ~saved.stopped
    /\ Panel # "none"
    /\ Advance(Panel, latest[Panel].id)
    /\ Authorize(Panel, latest[Panel].id)
    /\ UNCHANGED <<agent, latest, approval, saved, click>>
Open ==
    /\ ~saved.stopped
    /\ click = NoClick
    /\ Panel # "none"
    /\ click' = [lane |-> Panel, id |-> latest[Panel].id]
    /\ UNCHANGED <<agent, latest, approval, saved, viewed, acknowledged>>
Confirm ==
    /\ ~saved.stopped
    /\ click # NoClick
    /\ IF click.lane = "main" \/ latest[click.lane].id = click.id
       THEN /\ Advance(click.lane, click.id)
            /\ Authorize(click.lane, click.id)
       ELSE UNCHANGED <<viewed, acknowledged>>
    /\ UNCHANGED <<agent, latest, approval, saved>>
    /\ click' = NoClick

ToggleApproval ==
    /\ ~saved.stopped
    /\ approval' = ~approval
    /\ UNCHANGED <<agent, latest, viewed, click, saved, acknowledged>>

\* Successful clean shutdown and restore. No more host events arrive
\* between the final flush and reopening. Live turns must be replayed.
Stop ==
    /\ ~saved.stopped
    /\ saved' = [stopped |-> TRUE, receipts |-> viewed]
    /\ UNCHANGED <<agent, latest, viewed, approval, click, acknowledged>>
Restart ==
    /\ saved.stopped
    /\ viewed' = saved.receipts
    /\ saved' = [stopped |-> FALSE, receipts |-> Zero]
    /\ latest' = Empty
    /\ approval' = FALSE
    /\ click' = NoClick
    /\ UNCHANGED <<agent, acknowledged>>

Next ==
    \/ \E c \in Lanes, n \in Turns, p \in {"running", "finished"} : Turn(c, n, p)
    \/ \E id \in 1..3, at \in {9, 10, 11, 12, 13, 19, 20, 21, 22, 23} : Submit(id, at)
    \/ Mark \/ Open \/ Confirm \/ ToggleApproval \/ Stop
    \/ Restart

\* Compare the stored prefix with the independent history in both directions.
Covered == UNION {{<<c, i>> : i \in 1..viewed[c]} : c \in Lanes}
NoFalseRead == Covered \subseteq acknowledged
NoLostRead == acknowledged \subseteq Covered

Owed == {c \in Lanes : latest[c].phase = "finished" /\ <<c, latest[c].id>> \notin acknowledged}
Visible == ~approval /\ Owed # {}
SurfaceAgreement ==
    /\ Bell = Visible
    /\ Waveform = (approval \/ Working \/ Visible)
    /\ IF Visible THEN Panel \in Owed /\ (\A c \in Owed : Time(Panel) >= Time(c))
       ELSE Panel = "none"
ConcurrentWork ==
    /\ WaveformWorking = (~approval /\ Working)
    /\ TaskTarget = (IF Working THEN "none" ELSE Panel)
=========================================================================
