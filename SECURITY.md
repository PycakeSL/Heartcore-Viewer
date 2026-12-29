# Security

- Do not send Heartcore's problems to the Aurora Viewer team: they do not make
  it. If you can show the same problem in an unmodified Aurora Viewer, tell
  them there, privately, following their own `SECURITY.md`.
- Open an [issue](https://github.com/PycakeSL/Heartcore-Viewer/issues) that
  only says you found a security problem, without what it is: issues are
  public. The answer says where to send the details privately: the version
  (Help › About), the affected part and the steps to reproduce it. Leave out
  any password, token, capability URL or personal data.

What to know about this code:

- it sends no report and never updates itself: it only says that a new version
  is on the [releases page](https://github.com/PycakeSL/Heartcore-Viewer/releases), and
  a fix of Aurora's reaches Heartcore only when someone merges it (`git fetch upstream`, AGENTS.md,
  section 5). Look at Aurora's releases for security fixes;
- on Windows it downloads the media plugins from its own releases, with their
  size and SHA-256 pinned in the source (`crates/aurora-updater`).

Test with your own accounts, objects and computers only, and follow the Second
Life Terms of Service.
