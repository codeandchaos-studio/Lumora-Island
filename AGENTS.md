# Lumora Island Workspace Guidelines

## End-of-Task Website Sync Rule (Mandatory)

At the very end of every final response whenever you make updates, add features, fix bugs/glitches/errors, or prepare a release for Lumora Island, you MUST include a clear **one-line conclusion** telling the user whether they need to update their separate website portal chat (`website/`):

- **If the change is a major update, full UI redesign, or adds new user-facing features that need updated previews or capability cards on the website portal**, end with:
  `Website Sync: Update needed. Tell your website chat: "We released vX.Y.Z, check the main app repo and release and update the website."` (replace `vX.Y.Z` with the release version, e.g. `v2.0.0`).
- **If the change is only a bug fix, glitch fix, error fix, internal change, or patch/minor release without new interactive website demos**, end with:
  `Website Sync: No manual update needed. The live website updates automatically from GitHub.`

## Repository Boundaries

- Never stage, commit, or push `website/` inside the main `Lumora-Island` repository (`/website/` is intentionally kept in `.gitignore` and maintained in its own repository).
- Never delete existing v1.0/v2.0 desktop capabilities when adding new ones unless explicitly requested.
- Keep user-facing text, release notes, and installers free of AI boilerplate and heavy technical jargon.
