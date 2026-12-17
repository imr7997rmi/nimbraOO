# nimbraOO

Personal fork of [Nimbra](https://github.com/nimbra-mail/desktop) (MIT), part of SuitOO.

Branches:

- `main`: mirror of `nimbra-mail/desktop` `main`.
- `mejoras`: every mod together (default branch).
- `mods/*`: one branch per mod.

## Mods

### Nextcloud links (`mods/nextcloud-links`)

Ported from emailOO (#4), inspired by eM Client.

- A file dropped on the composer from the folder the Nextcloud desktop client syncs asks
  whether to attach it or send a public download link instead.
- The link is made with the OCS share API on the file already on the server: nothing is
  uploaded again. Optional password (generated) and expiry (1 day, 30 days, never).
- The synced folder and its remote path are read from the desktop client's
  `nextcloud.cfg` unless set by hand.
- Settings › Composing › Nextcloud links: server, user, app password (kept in the
  keychain), synced folder, folder on the server.
- Code: `src/nextcloud.rs`, `src/settings_nextcloud.rs`, `insertLink` in
  `src/editor.html`, the question in `src/composer.rs` (`files_dropped`, `CloudDrop`).

## Following upstream

```bash
git fetch upstream
git switch main && git merge --ff-only upstream/main && git push origin main
git switch mejoras && git merge main
```
