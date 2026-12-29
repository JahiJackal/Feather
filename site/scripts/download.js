(() => {
  const REPO = "JahiJackal/Feather";
  const RELEASES_PAGE = `https://github.com/${REPO}/releases/latest`;
  const API_URL = `https://api.github.com/repos/${REPO}/releases/latest`;

  const PLATFORMS = {
    windows: {
      label: "Windows",
      tabId: "tab-win",
      match: (name) => /windows-x86_64\.zip$/i.test(name),
    },
    portable: {
      label: "Windows Portable",
      tabId: "tab-portable",
      match: (name) => /windows-x86_64-portable\.exe$/i.test(name),
    },
    macos: {
      label: "macOS",
      tabId: "tab-mac",
      match: (name) => /macos-universal\.zip$/i.test(name),
    },
    linux: {
      label: "Linux",
      tabId: "tab-linux",
      match: (name) => /x86_64\.AppImage$/i.test(name),
    },
  };

  function detectPlatform() {
    const raw = (
      navigator.userAgentData?.platform ||
      navigator.platform ||
      navigator.userAgent ||
      ""
    ).toLowerCase();

    if (raw.includes("win")) return "windows";
    if (raw.includes("mac") || raw.includes("darwin")) return "macos";
    if (raw.includes("linux") && !raw.includes("android")) return "linux";
    return null;
  }

  function applyPlatformLabels(platformKey) {
    if (!platformKey || !PLATFORMS[platformKey]) return;
    const { label, tabId } = PLATFORMS[platformKey];

    document.querySelectorAll("[data-auto-download]").forEach((el) => {
      const textEl = el.querySelector("[data-download-label]") || el;
      textEl.textContent = `Download for ${label}`;
    });

    const tabInput = document.getElementById(tabId);
    if (tabInput) tabInput.checked = true;
  }

  async function hydrateLatestRelease(platformKey) {
    try {
      const res = await fetch(API_URL, {
        headers: { Accept: "application/vnd.github+json" },
      });
      if (!res.ok) return;
      const release = await res.json();
      const assets = Array.isArray(release.assets) ? release.assets : [];
      const tag = release.tag_name || "";

      if (tag) {
        document.querySelectorAll("[data-latest-version]").forEach((el) => {
          el.textContent = tag;
        });
      }

      const resolved = {};
      for (const [key, cfg] of Object.entries(PLATFORMS)) {
        const asset = assets.find((a) => cfg.match(a.name || ""));
        if (asset && asset.browser_download_url) {
          resolved[key] = asset;
        }
      }

      document.querySelectorAll("[data-platform-download]").forEach((el) => {
        const key = el.getAttribute("data-platform-download");
        const asset = resolved[key];
        if (asset) {
          el.setAttribute("href", asset.browser_download_url);
          el.removeAttribute("target");
        }
      });

      const primaryAsset = platformKey ? resolved[platformKey] : null;
      document.querySelectorAll("[data-auto-download]").forEach((el) => {
        if (primaryAsset) {
          el.setAttribute("href", primaryAsset.browser_download_url);
          el.removeAttribute("target");
        } else {
          el.setAttribute("href", RELEASES_PAGE);
        }
      });

      document.querySelectorAll("[data-auto-download-meta]").forEach((el) => {
        if (primaryAsset) {
          el.textContent = `${tag} · ${primaryAsset.name}`;
        } else if (tag) {
          el.textContent = `Latest release ${tag} · Windows, macOS & Linux`;
        }
      });
    } catch {
      // Offline or API rate-limited: links gracefully remain pointed at releases/latest.
    }
  }

  const platformKey = detectPlatform();
  applyPlatformLabels(platformKey);
  hydrateLatestRelease(platformKey);
})();
