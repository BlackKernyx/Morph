# 0.2 release gate

Keep v0.1.0-rc.1 intact. Only after review and owner approval, push the validated commit, check Windows CI, then tag v0.2.0-rc.2. Prepare a draft pre-release with RELEASE_NOTES.md. Attach Morph-Setup.exe, Morph-Portable.zip, Morph-0.2.0-rc.2-source.zip and SHA256SUMS from the same out directory. Verify all digests and match source contents to Git. The draft workflow builds a separate MSVC set and requires guest retesting. Never mix builds. Check the links and integrity again after release.
