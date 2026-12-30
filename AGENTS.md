# Lumora Island Workspace Guidelines

## End-of-Task Website & Microsoft Store Sync Rules (Mandatory)

At the very end of every final response whenever you make updates, add features, fix bugs/glitches/errors, or prepare a release for Lumora Island, you MUST include two clear **one-line / concise conclusions** telling the user whether they need to update their website portal (`website/`) AND Microsoft Store Partner Center:

1. **Website Sync Rule:**
   - **Major update / UI redesign / new user-facing features**:
     `Website Sync: Update needed. Tell your website chat: "We released vX.Y.Z, check the main app repo and release and update the website."` (replace `vX.Y.Z` with the release version, e.g. `v1.1.0`).
   - **Bug fixes, internal changes, or patch/minor releases without new interactive website demos**:
     `Website Sync: No manual update needed. The live website updates automatically from GitHub.`

2. **Microsoft Store Update Rule (Store ID `9N9QK7WCFTPV`):**
   - **Whenever a new version or user-facing Store release (`vX.Y.Z`) is built or prepared**, end with:
     `Store Sync: Update needed -> In Partner Center (Lumora Island / 9N9QK7WCFTPV), click Update -> Packages -> replace with LumoraIsland-Store-X.Y.Z.msix -> Store listings -> update "What's new" -> Submit to the Store.`
   - **When changes are local-only / unreleased / docs-only without a new version**:
     `Store Sync: No Store upload needed yet (run .\release patch/minor when ready to publish).`

## Repository Boundaries

- Never stage, commit, or push `website/` inside the main `Lumora-Island` repository (`/website/` is intentionally kept in `.gitignore` and maintained in its own repository).
- Never delete existing v1.0/v2.0 desktop capabilities when adding new ones unless explicitly requested.
- Keep user-facing text, release notes, and installers free of AI boilerplate and heavy technical jargon.
