# Sovkyn — Safe Personal Expense, To-Do & Daily Life Vault (100% Rust)

**Sovkyn** is a cross-platform, privacy-first personal assistant built in a single **Rust Cargo Workspace**:
- **Web (GitHub Pages):** Pure-Rust **Leptos** frontend compiled to **WebAssembly** via **Trunk** (`.github/workflows/deploy-pages.yml`).
- **Mobile & Desktop (Android Play Store `.aab`, iOS Xcode project, Windows/macOS/Linux):** Wrapped with **Tauri v2** (`src-tauri/`) sharing the same Rust core and WASM UI.
- **Cloud Sync (Optional & UID-Isolated):** Pure-Rust **Firebase Auth + Cloud Firestore REST client** (`crates/app-core/src/firebase.rs`) secured by strict user-scoped [`firebase/firestore.rules`](./firebase/firestore.rules). Works out-of-the-box offline in **Local Vault mode**.

---

## Workspace Structure

```text
Sovkyn/
├── crates/
│   ├── app-core/              # Pure Rust models, INR ₹ formatting, IST time, analytics, JSON/CSV backups, Firebase REST
│   └── app-web/               # Leptos WASM UI (Today Hub, Expenses, To-Dos, Daily Life, Vault & Cloud)
├── src-tauri/                 # Tauri v2 shell for Android, iOS, and Desktop
├── firebase/
│   ├── firestore.rules        # Strict UID-isolated Firestore rules
│   └── README.md              # Step-by-step Firebase setup
└── .github/workflows/
    └── deploy-pages.yml       # Auto-deploys WebAssembly build to GitHub Pages on push to main
```

---

## India-First & Safety Design
- **Exact Paise Accounting (`i64`):** Stores money in integer paise (`amount_paise`) and formats using Indian grouping (`₹1,25,000.00`).
- **IST (`UTC+05:30`) Boundaries:** "Today" and monthly budget windows align to Indian midnight.
- **Safe Deletions & Backups:** Two-step delete confirmations plus one-click full JSON vault backup/restore and CSV exports.
- **Strict UID Isolation:** Only `request.auth.uid == userId` can read or write your Firebase documents.

---

## Local Development

### 1. Run Core Unit Tests
```powershell
cargo test -p app-core
```

### 2. Run Web App Locally
```powershell
trunk serve --config crates/app-web/Trunk.toml
```
Then open `http://localhost:8080`.

### 3. Build Static Bundle (for GitHub Pages / Tauri)
```powershell
trunk build --release --config crates/app-web/Trunk.toml
```
Output is generated in `crates/app-web/dist/`.

---

## GitHub Pages Deployment
1. Push this repository to `main` (`https://github.com/kaushalboii/Sovkyn`).
2. In GitHub **Settings -> Pages**, set **Source** to **GitHub Actions**.
3. *(Optional)* In **Settings -> Secrets and variables -> Actions**, add `SOVKYN_FIREBASE_API_KEY` and `SOVKYN_FIREBASE_PROJECT_ID` (or configure them inside the app's **Vault & Cloud** tab).

---

## GitHub Releases (Web, Desktop, Android & iOS Source)
Push a version tag to automatically build and publish release assets (Web WASM zip, Windows/Linux/macOS installers, Android `.apk`/`.aab`, and the generated iOS Xcode project archive):
```powershell
git tag v0.1.0
git push origin v0.1.0
```
Releases appear at `https://github.com/kaushalboii/Sovkyn/releases`.

---

## Mobile Builds (Android Play Store & iOS via Tauri v2)

### Android (`.aab` for Google Play Store)
1. Install Android Studio (SDK + NDK) and set `ANDROID_HOME` and `NDK_HOME`.
2. Add Rust Android targets:
   ```powershell
   rustup target add aarch64-linux-android armv7-linux-androideabi i686-linux-android x86_64-linux-android
   ```
3. Initialize and build:
   ```powershell
   cargo tauri android init
   cargo tauri android build --aab
   ```

### iOS (Source Committed in Git, Built on macOS/Xcode)
On macOS with Xcode installed:
```bash
rustup target add aarch64-apple-ios x86_64-apple-ios aarch64-apple-ios-sim
cargo tauri ios init
cargo tauri ios build
```
Commit `src-tauri/gen/apple` so the iOS source stays versioned in Git for App Store release.
