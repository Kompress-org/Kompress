"use strict";

(() => {
  const token = location.hash.slice(1);
  history.replaceState(null, "", location.pathname);
  const button = document.getElementById("continue");
  const status = document.getElementById("status");
  let ceremony;
  const decode = (value) => Uint8Array.from(atob(value.replace(/-/g, "+").replace(/_/g, "/")), (c) => c.charCodeAt(0));
  const encode = (value) => btoa(String.fromCharCode(...new Uint8Array(value))).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");

  async function post(path, credential = null) {
    const response = await fetch(`/passkeys/${path}`, {
      method: "POST", credentials: "omit", cache: "no-store", redirect: "error",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ token, credential }),
    });
    if (!response.ok) throw new Error("This passkey request failed or expired. Return to Komp and start again.");
    return response.status === 204 ? null : response.json();
  }

  function options(payload) {
    const key = payload.publicKey;
    key.challenge = decode(key.challenge);
    if (key.user) key.user.id = decode(key.user.id);
    for (const field of ["allowCredentials", "excludeCredentials"]) {
      if (key[field]) key[field] = key[field].map((entry) => ({ ...entry, id: decode(entry.id) }));
    }
    return { publicKey: key };
  }

  function serialize(credential) {
    const r = credential.response;
    const response = { clientDataJSON: encode(r.clientDataJSON) };
    if (r.attestationObject) response.attestationObject = encode(r.attestationObject);
    if (r.authenticatorData) response.authenticatorData = encode(r.authenticatorData);
    if (r.signature) response.signature = encode(r.signature);
    if (r.userHandle) response.userHandle = encode(r.userHandle);
    if (typeof r.getTransports === "function") response.transports = r.getTransports();
    return { id: credential.id, rawId: encode(credential.rawId), type: credential.type,
      response, extensions: credential.getClientExtensionResults() };
  }

  button.addEventListener("click", async () => {
    if (!ceremony || button.disabled) return;
    button.disabled = true;
    status.textContent = "Waiting for your passkey…";
    try {
      const credential = ceremony.kind === "register"
        ? await navigator.credentials.create(options(ceremony.options))
        : await navigator.credentials.get(options(ceremony.options));
      if (!credential) throw new Error("No passkey was selected.");
      await post("finish", serialize(credential));
      status.textContent = "Passkey confirmed. Return to Komp to see the result. You can close this page.";
    } catch (error) {
      await post("fail").catch(() => {});
      status.textContent = error.name === "NotAllowedError"
        ? "Passkey confirmation was cancelled or timed out. Return to Komp to try again."
        : error.message;
    }
  });

  (async () => {
    try {
      if (!/^[a-f0-9]{64}$/.test(token) || !window.isSecureContext || !window.PublicKeyCredential) {
        throw new Error("This browser or address cannot use passkeys. Open a new request from Komp in a supported browser.");
      }
      ceremony = await post("options");
      document.getElementById("action").textContent = ceremony.action;
      document.getElementById("account").textContent = `Account: ${ceremony.username}`;
      button.disabled = false;
    } catch (error) {
      await post("fail").catch(() => {});
      status.textContent = error.message;
    }
  })();
})();
