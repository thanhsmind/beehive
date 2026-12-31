# spike

A question to answer cheaply before the build: pick the situation below and open its file.

## Situations

- `prototype` — prototype, mock it up, sketch this, try this layout, spike, proof of concept, which approach, which behavior, which timing, explore a UI or interaction before committing, làm thử, dựng thử, vẽ nháp, thử bố cục, thử nghiệm nhanh, chọn hướng nào — delivers: the design decision with each variant's observed evidence and a recommendation, logged with `bee decisions log`, the throwaway deleted

No situation fits, or the work is large and cross-cutting: use bee-figure-it-out.

A spike opens on its own only for a migration, security, an external side
effect, or work with no in-repo precedent. It asks one YES/NO question, says its
time limit before, and tries one time. The result is YES, NO, unclear with a
significant risk, or unclear with a low risk. No follow-up spike opens for the
same question. A prototype that the user asked for stays allowed.

Proof floor: the cap refuses a result weaker than this class's floor and names it when it refuses.
