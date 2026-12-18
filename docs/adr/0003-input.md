# 0003 · Separate intent and authority
Status — accepted.
A parsed command can outlive its target or arrive from an untrusted source.
Route all commands through a deterministic gate and recheck targets at execution.
Keep dry-run inert. Never fall back from accessibility to global input silently.
