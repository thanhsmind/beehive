#!/usr/bin/env bash
set -u
BEE="$1"; W="$2"
mkdir -p "$W/.bee" && cd "$W" || exit 1
git init -q . ; git config user.email t@example.invalid; git config user.name t
printf '{"version":1,"completed":true}' > .bee/onboarding.json
printf '{"phase":"executing","gates":{}}' > .bee/state.json
printf '{}' > .bee/config.json
echo a > f; git add f; git commit -qm A; A=$(git rev-parse HEAD)
echo b > f; git commit -qam B; B=$(git rev-parse HEAD)
echo c > f; git commit -qam C; C=$(git rev-parse HEAD)
rec(){ printf '{"green":%s,"head":"%s","commands":[{"command":"x","exit":%s}]}' "$2" "$1" "$3" > "$4"; }
rec $B false 1 b.json; rec $C true 0 c.json
echo "report of build A" > proof.md; D=$(sha256sum proof.md | cut -d' ' -f1)
req(){ cat > "$1" <<J
{"schema":"bee-verify-request/1","request_id":"$2","event_id":"$3","project":"p","goal_id":"g","task_id":"t","profile":"code","expected_revision":"$4","criteria":[{"criterion_id":"AC","text":"$8","required":true,"evidence_kind":"test"}],"evidence":[{"criterion_id":"AC","evidence_ref":"$5","executor":"$6"}],"issued_at":"$7"}
J
}
v(){ "$BEE" verdict "$@" --json 2>/dev/null | python3 -c 'import json,sys;d=json.load(sys.stdin);print({k:d.get(k) for k in("event_id","verification","reasons","expected_revision","revision","unchanged","error") if k in d})'; }
echo "H1 an artifact with no build passes on B"
req q1.json r1 e1 $B "artifact:proof.md@$D" reviewer 2026-12-25T01:00:00Z "one result"; v check --request q1.json
echo "H2 a replay of old build B with a new event id hides C"
req q2.json r2 e1 $C "bee-test-record:c.json#$C" bee-test 2026-12-25T01:00:00Z "one result"; v check --request q2.json
req q3.json r2 e2 $B "bee-test-record:b.json#$B" bee-test 2026-12-25T02:00:00Z "one result"; v check --request q3.json
echo "show:"; v show --request-id r2; echo "C=$C B=$B"
echo "H3 criteria are relocked with no reason"
req q4.json r3 e1 $B x bee-test 2026-12-25T01:00:00Z "one result"; v criteria lock --request q4.json
req q5.json r3 e1 $B x bee-test 2026-12-25T01:00:00Z "one or two results"; v criteria lock --request q5.json
echo "H4 a green command that ran zero cases passes"
printf '{"green":true,"head":"%s","commands":[{"command":"true # 0 tests","exit":0}]}' $B > z.json
req q6.json r4 e1 $B "bee-test-record:z.json#$B" bee-test 2026-12-25T01:00:00Z "one result"; v check --request q6.json
