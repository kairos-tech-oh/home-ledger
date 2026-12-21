// The sponsor theme packs. Signing in, fetching and every check happen in
// Rust; this only asks and reports.
import { invoke } from "@tauri-apps/api/core";

export interface SponsorStatus {
  /** False when this build has no GitHub App to sign in through. */
  available: boolean;
  signedIn: boolean;
  login: string;
}

export interface SignIn {
  userCode: string;
  verificationUri: string;
  deviceCode: string;
  interval: number;
  expiresIn: number;
}

export interface SignInCheck {
  state: "waiting" | "done" | "expired" | "denied";
  interval: number;
  login: string;
}

export interface Checked {
  added: string[];
  updated: string[];
  addedStyles: string[];
  updatedStyles: string[];
  unchanged: number;
  skipped: string[];
}

export const sponsorThemes = {
  status: () => invoke<SponsorStatus>("sponsor_themes_status"),
  signIn: () => invoke<SignIn>("sponsor_themes_sign_in"),
  signInCheck: (deviceCode: string) =>
    invoke<SignInCheck>("sponsor_themes_sign_in_check", { deviceCode }),
  signOut: () => invoke<boolean>("sponsor_themes_sign_out"),
  check: () => invoke<Checked>("sponsor_themes_check"),
};
