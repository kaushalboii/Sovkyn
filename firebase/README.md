# Sovkyn Firebase Setup Guide

Sovkyn works out-of-the-box in **Local Vault mode** (browser/device storage) and supports **Firebase Cloud Sync** with strict per-user isolation.

## 1. Create a Firebase Project
1. Go to [Firebase Console](https://console.firebase.google.com/) and create a project (e.g. `sovkyn-personal`).
2. **Authentication:**
   - Open **Build -> Authentication -> Get started**.
   - Under **Sign-in method**, enable **Email/Password**.
3. **Cloud Firestore:**
   - Open **Build -> Firestore Database -> Create database**.
   - Choose a region (for India, **`asia-south1 (Mumbai)`** is recommended for lowest latency).
   - Start in **Production mode**.
4. **Apply Security Rules:**
   - Open the **Rules** tab in Firestore and paste the contents of [`firestore.rules`](./firestore.rules), then click **Publish**.
5. **Get Your Web API Key & Project ID:**
   - Go to **Project Settings (gear icon) -> General**.
   - Copy **Project ID** and **Web API Key** (if Web API Key is not shown yet, register a Web App `</>` under "Your apps").

## 2. Connect Sovkyn
You have two safe ways to connect:
- **In the App UI:** Open **Settings -> Cloud Sync (Firebase)**, paste your **Project ID** and **Web API Key**, and Sign Up / Sign In.
- **At Build Time (GitHub Pages):** Add repository secrets `SOVKYN_FIREBASE_API_KEY` and `SOVKYN_FIREBASE_PROJECT_ID` in GitHub Settings -> Secrets and variables -> Actions.
