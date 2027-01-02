# Morph 0.3.0 — release checklist

1. Review the locked Windows x64 MSVC build, source inventory and test results. Confirm the installer and portable binaries share the exact digest. Keep prior public releases intact.
2. Package source, license and notices, Setup and Portable with SHA-256 manifests. Exclude local notes, test captures, design references, development configuration and personal profiles. Verify extracted source and artifact hashes.
3. Test install/update, rollback, profile retention and desktop/taskbar recovery in an isolated Windows Sandbox. Record actual limitations and ignored tests.
4. Review the exact release candidate with the maintainer, then publish the accepted artifacts under the matching version tag. Do not mix local and CI artifacts.
