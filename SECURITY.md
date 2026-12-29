# Security

Please report a security problem privately through [the Security tab](https://github.com/VED2107/skill-deck/security/advisories/new), not in an issue. You get an answer within a week. Fixes go into the newest version only.

Worth reporting: a skill file that makes the app run something, a way to deliver text to a session the user did not choose, a path that escapes the app's folder, or a way to pass off a false update.

How updates are protected: the app talks to GitHub over HTTPS only, accepts only the installer from this repository's release page, and compares its SHA-256 with the one GitHub reports. Each installer also has a build attestation:

```
gh attestation verify SkillDeckSetup.exe --repo VED2107/skill-deck
```

The installer has no code signing certificate yet, so Windows shows its publisher as unknown.
