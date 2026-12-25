# Security

Heartcore Viewer is a private modification of Aurora Viewer and has no public
address yet.

- Do not send Heartcore's problems to the Aurora Viewer team: they do not make
  it. If you can show the same problem in an unmodified Aurora Viewer, tell
  them there, privately, following their own `SECURITY.md`.
- Tell the person who gave you Heartcore, privately: the version (Help ›
  About), the affected part and the steps to reproduce it. Leave out any
  password, token, capability URL or personal data.

What to know about this code:

- it has no update check and sends no report: a fix of Aurora's reaches
  Heartcore only when someone merges it (`git fetch upstream`, AGENTS.md,
  section 5). Look at Aurora's releases for security fixes;
- it downloads the media plugins from Aurora Viewer's releases, with their
  size and SHA-256 pinned in the source (`crates/aurora-updater`).

Test with your own accounts, objects and computers only, and follow the Second
Life Terms of Service.
