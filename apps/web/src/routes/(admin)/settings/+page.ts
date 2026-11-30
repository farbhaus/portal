import type { PageLoad } from "./$types";
import type { Preset } from "$lib/components";

export type EmailStatus = {
  configured: boolean;
  smtp_host: string | null;
  smtp_port: number;
  smtp_username: string | null;
  smtp_from: string | null;
  smtp_use_tls: boolean;
  smtp_starttls: boolean;
  notify_email: string;
  has_password: boolean;
};

export type FrameioStatus = {
  connected: boolean;
  adobe_email?: string | null;
  expires_at?: string | null;
  needs_refresh?: boolean | null;
  scopes?: string | null;
};

export type FrameioConfigStatus = {
  configured: boolean;
  client_id: string | null;
  has_secret: boolean;
  redirect_uri: string;
};

export type Passkey = {
  id: string;
  name: string | null;
  created_at: string;
  last_used_at: string | null;
};
export type SecurityStatus = { totp_enabled: boolean; passkeys: Passkey[] };
export type BrandingStatus = {
  has_logo: boolean;
  logo_updated_at: string | null;
  brand_display_name: string | null;
  brand_accent_color: string | null;
};

export type FiotransferStatus = {
  imports_folder: string;
  exports_folder: string;
  /** Download pages suggest FioTransfer to their recipients (#114). */
  suggest_on_downloads: boolean;
  defaults: { imports_folder: string; exports_folder: string };
};

export const load: PageLoad = async ({ fetch }) => {
  const [emailRes, frameioRes, frameioConfigRes, securityRes, brandingRes, presetsRes, fiotransferRes] = await Promise.all([
    fetch("/api/settings/email"),
    fetch("/api/frameio/status"),
    fetch("/api/settings/frameio-config"),
    fetch("/api/settings/security"),
    fetch("/api/settings/branding"),
    fetch("/api/link-presets"),
    fetch("/api/settings/fiotransfer"),
  ]);
  const email: EmailStatus = emailRes.ok
    ? await emailRes.json()
    : {
        configured: false,
        smtp_host: null,
        smtp_port: 587,
        smtp_username: null,
        smtp_from: null,
        smtp_use_tls: false,
        smtp_starttls: true,
        notify_email: "",
        has_password: false,
      };
  const frameio: FrameioStatus = frameioRes.ok ? await frameioRes.json() : { connected: false };
  const frameioConfig: FrameioConfigStatus = frameioConfigRes.ok
    ? await frameioConfigRes.json()
    : { configured: false, client_id: null, has_secret: false, redirect_uri: "" };
  const security: SecurityStatus = securityRes.ok
    ? await securityRes.json()
    : { totp_enabled: false, passkeys: [] };
  const branding: BrandingStatus = brandingRes.ok
    ? await brandingRes.json()
    : { has_logo: false, logo_updated_at: null, brand_display_name: null, brand_accent_color: null };
  const presets: Preset[] = presetsRes.ok ? await presetsRes.json() : [];
  const lanes = { imports_folder: "MEDIA_IN", exports_folder: "EXPORTS" };
  const fiotransfer: FiotransferStatus = fiotransferRes.ok
    ? await fiotransferRes.json()
    : { ...lanes, suggest_on_downloads: true, defaults: lanes };
  return { email, frameio, frameioConfig, security, branding, presets, fiotransfer };
};
