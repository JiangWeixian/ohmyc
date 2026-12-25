----------------------- MODULE AssistantSnapshots -----------------------
EXTENDS Naturals, FiniteSets

\* One approval, one watcher push, one poll and a push from its resolver.
\* Each snapshot is captured under Running.store, then delivered independently.
Sources == {"watcher", "poll", "resolver"}
VARIABLES pending, unread, flights, displayed, highest, cleared
vars == <<pending, unread, flights, displayed, highest, cleared>>

Init == /\ pending = TRUE
        /\ unread = Sources
        /\ flights = {}
        /\ displayed = [revision |-> 0, waiting |-> TRUE]
        /\ highest = 0
        /\ cleared = FALSE

\* AssistantStore.apply_from_client(ApprovalResolved)
Resolve == /\ pending
           /\ pending' = FALSE
           /\ UNCHANGED <<unread, flights, displayed, highest, cleared>>

\* Running.snapshot assigns the revision in the same critical section.
Capture(source) ==
    /\ source \in unread
    /\ (source = "resolver" => ~pending)
    /\ unread' = unread \ {source}
    /\ flights' = flights \cup {[revision |-> 1 + Cardinality(Sources \ unread), waiting |-> pending]}
    /\ UNCHANGED <<pending, displayed, highest, cleared>>

\* useAssistant compares at cache commit for both pushes and reads.
Deliver(msg) ==
    /\ msg \in flights
    /\ flights' = flights \ {msg}
    /\ displayed' = IF msg.revision > displayed.revision THEN msg ELSE displayed
    /\ highest' = IF msg.revision > highest THEN msg.revision ELSE highest
    /\ cleared' = (cleared \/ ~msg.waiting)
    /\ UNCHANGED <<pending, unread>>

Done == /\ unread = {} /\ flights = {}
        /\ UNCHANGED vars
Next == Resolve
        \/ (\E source \in Sources : Capture(source))
        \/ (\E msg \in flights : Deliver(msg))
        \/ Done

NewestDelivered == displayed.revision = highest
NoResurrection == cleared => ~displayed.waiting
Converged == (unread = {} /\ flights = {}) => ~displayed.waiting
=========================================================================
