using System;
using System.Collections.Generic;
using System.Linq;
using System.Threading.Tasks;
using Blish_HUD.Controls;
using Blish_HUD.GameServices;
using Blish_HUD.Overlay.SelfUpdater;
using Blish_HUD.Overlay.SelfUpdater.Controls;
using Blish_HUD.Settings;
using Flurl.Http;
using Newtonsoft.Json;

namespace Blish_HUD.Overlay {
    public sealed class OverlayUpdateHandler : ServiceModule<OverlayService> {

        private static readonly Logger Logger = Logger.GetLogger<OverlayUpdateHandler>();

        private const string UPDATE_SETTINGS = nameof(OverlayUpdateHandler) + "Configuration";

        private const string GITHUB_RELEASES_URL = "https://api.github.com/repos/Lyfts/Blish-HUD-Linux/releases?per_page=20";
        private const string SHA256_PREFIX       = "sha256:";

        private CoreVersionManifest[] _availableUpdates = Array.Empty<CoreVersionManifest>();

        private SettingEntry<SemVer.Version> _lastAcknowledgedUpdate;
        private SettingEntry<bool>           _notifyOfNewReleases;

        private int _releaseLoadAttemptsRemaining = 3;

        /// <summary>
        /// The last update <see cref="SemVer.Version"/> that was acknowledged by the user.
        /// </summary>
        public SemVer.Version LastAcknowledgedRelease {
            get => _lastAcknowledgedUpdate.Value;
            set => _lastAcknowledgedUpdate.Value = value;
        }

        public bool NotifyOfNewReleases {
            get => _notifyOfNewReleases.Value;
            set => _notifyOfNewReleases.Value = value;
        }

        private SelfUpdateWindow _activeUpdateWindow;

        /// <summary>
        /// The highest version release.  Will include prereleases only if <see cref="PrereleasesVisible"/> is <c>true</c>.
        /// </summary>
        public CoreVersionManifest LatestRelease => _availableUpdates.Where(manifest => GameService.Overlay.ShowPreviews.Value || !manifest.IsPrerelease)
                                                                     .OrderByDescending(manifest => manifest.Version)
                                                                     .FirstOrDefault();

        internal OverlayUpdateHandler(OverlayService service) : base(service) { /* NOOP */ }

        public override void Load() {
            DefineOverlayUpdateSettings(GameService.Settings.RegisterRootSettingCollection(UPDATE_SETTINGS));
            NotifyPendingNexusRestart();
            BeginLoadReleases(GITHUB_RELEASES_URL);
        }

        private void NotifyPendingNexusRestart() {
            if (SelfUpdateUtil.NexusDllUpdated) {
                GameService.Overlay.QueueMainThreadUpdate(_ =>
                    ScreenNotification.ShowNotification("Blish HUD Nexus addon was updated.\nPlease restart Guild Wars 2 to apply the update.",
                                                        ScreenNotification.NotificationType.Info,
                                                        duration: 10));
            } else if (SelfUpdateUtil.NexusDllUpdateFailed) {
                GameService.Overlay.QueueMainThreadUpdate(_ =>
                    ScreenNotification.ShowNotification("Blish HUD updated, but blish_hud_nexus.dll could not be replaced.\nPlease restart Guild Wars 2 and update it manually if needed.",
                                                        ScreenNotification.NotificationType.Warning,
                                                        duration: 10));
            }
        }

        private void DefineOverlayUpdateSettings(SettingCollection settingCollection) {
            _lastAcknowledgedUpdate = settingCollection.DefineSetting(nameof(this.LastAcknowledgedRelease), new SemVer.Version("0.0.0"));
            _notifyOfNewReleases    = settingCollection.DefineSetting(nameof(this.NotifyOfNewRelease),      true);
        }

        private static string GetUserAgent() => $"Blish-HUD-Linux/{Program.OverlayVersion}";

        private void BeginLoadReleases(string releasesUrl) {
            LoadForkReleasesAsync(releasesUrl)
                       .ContinueWith(async coreVersionManifestTask => {
                             if (coreVersionManifestTask.Exception == null) {
                                 HandleLoadingReleases(coreVersionManifestTask.Result);
                             } else if (_releaseLoadAttemptsRemaining <= 0) {
                                 Logger.Warn(coreVersionManifestTask.Exception, "Failed to load list of release versions from '{0}'.", releasesUrl);
                             } else {
                                 // We're gonna try again in case it was just a blip
                                 _releaseLoadAttemptsRemaining--;

                                 await Task.Delay(1000);

                                 BeginLoadReleases(releasesUrl);
                             }
                        });
        }

        private static async Task<CoreVersionManifest[]> LoadForkReleasesAsync(string releasesUrl) {
            var releases = await releasesUrl.WithHeader("User-Agent", GetUserAgent())
                                            .WithHeader("Accept", "application/vnd.github+json")
                                            .GetJsonAsync<GitHubRelease[]>();

            if (releases == null || releases.Length == 0) {
                return Array.Empty<CoreVersionManifest>();
            }

            var manifests = new List<CoreVersionManifest>();

            foreach (var release in releases) {
                if (release == null || release.Draft || release.Assets == null) {
                    continue;
                }

                if (!TryParseReleaseVersion(release.TagName, out var version)) {
                    continue;
                }

                var zipAsset = release.Assets.FirstOrDefault(asset => !string.IsNullOrWhiteSpace(asset?.Name)
                                                                   && asset.Name.EndsWith(".zip", StringComparison.OrdinalIgnoreCase)
                                                                   && !string.IsNullOrWhiteSpace(asset.BrowserDownloadUrl));
                if (zipAsset == null) {
                    continue;
                }

                string checksum = ExtractSha256(zipAsset.Digest);

                if (string.IsNullOrEmpty(checksum)) {
                    var checksumAsset = release.Assets.FirstOrDefault(asset => !string.IsNullOrWhiteSpace(asset?.Name)
                                                                            && string.Equals(asset.Name, zipAsset.Name + ".sha256", StringComparison.OrdinalIgnoreCase)
                                                                            && !string.IsNullOrWhiteSpace(asset.BrowserDownloadUrl));
                    if (checksumAsset != null) {
                        checksum = await TryDownloadChecksumAsync(checksumAsset.BrowserDownloadUrl);
                    }
                }

                manifests.Add(new CoreVersionManifest {
                    Url          = zipAsset.BrowserDownloadUrl,
                    Checksum     = checksum ?? string.Empty,
                    Version      = version,
                    IsPrerelease = release.Prerelease,
                    Changelog    = release.Body ?? string.Empty
                });
            }

            return manifests.ToArray();
        }

        internal static bool TryParseReleaseVersion(string tagName, out SemVer.Version version) {
            version = null;
            if (string.IsNullOrWhiteSpace(tagName)) {
                return false;
            }

            string normalized = tagName.Trim();
            if (normalized.StartsWith("v", StringComparison.OrdinalIgnoreCase)) {
                normalized = normalized.Substring(1);
            }

            try {
                version = new SemVer.Version(normalized, true);
                return true;
            } catch (ArgumentException) {
                return false;
            }
        }

        internal static string ExtractSha256(string digestOrText) {
            if (string.IsNullOrWhiteSpace(digestOrText)) {
                return string.Empty;
            }

            string trimmed = digestOrText.Trim();
            if (trimmed.StartsWith(SHA256_PREFIX, StringComparison.OrdinalIgnoreCase)) {
                trimmed = trimmed.Substring(SHA256_PREFIX.Length);
            }

            // Support standard "<hex>  <filename>" sha256sum format as well as bare hex
            int spaceIndex = trimmed.IndexOfAny(new[] { ' ', '\t', '\r', '\n' });
            string token = spaceIndex >= 0 ? trimmed.Substring(0, spaceIndex) : trimmed;

            return token.Length == 64 && token.All(IsHexChar) ? token : string.Empty;
        }

        private static bool IsHexChar(char c) => (c >= '0' && c <= '9')
                                              || (c >= 'a' && c <= 'f')
                                              || (c >= 'A' && c <= 'F');

        private static async Task<string> TryDownloadChecksumAsync(string checksumUrl) {
            try {
                string raw = await checksumUrl.WithHeader("User-Agent", GetUserAgent()).GetStringAsync();
                return ExtractSha256(raw);
            } catch (Exception ex) {
                Logger.Warn(ex, "Failed to download checksum from '{0}'.", checksumUrl);
                return string.Empty;
            }
        }

        private void HandleLoadingReleases(CoreVersionManifest[] coreVersionManifests) {
            _availableUpdates = coreVersionManifests;

            if (this.LatestRelease.Version != null
             && this.LatestRelease.Version > Program.OverlayVersion
             && this.LatestRelease.Version > this.LastAcknowledgedRelease) {
                // The latest release is newer than the current version of Blish HUD and hasn't been notified about, before.
                NotifyOfNewRelease(this.LatestRelease);
            }
        }

        private void NotifyOfNewRelease(CoreVersionManifest coreVersionManifest) {
            Logger.Info("New version (v{0}) of Blish HUD detected.", coreVersionManifest.Version);

            if (this.NotifyOfNewReleases && ExternalDirectxOverlay.AutoUpdatesEnabled) {
                ShowReleaseSplash(coreVersionManifest, true);
            }
        }

        internal void ShowReleaseSplash(CoreVersionManifest coreVersionManifest, bool subtle) {
            if (_activeUpdateWindow?.Parent == null) {
                // Release old window.
                _activeUpdateWindow = null;
            }

            _activeUpdateWindow ??= new SelfUpdateWindow(coreVersionManifest, subtle) {
                Parent = GameService.Graphics.SpriteScreen
            };

            if (!subtle) {
                _activeUpdateWindow.Show();
            }
        }

        public (bool Available, CoreVersionManifest NewManifest) GetUpdateAvailable() {
            if (!ExternalDirectxOverlay.AutoUpdatesEnabled) {
                return (false, default);
            }
            if (this.LatestRelease.Version != null && this.LatestRelease.Version > Program.OverlayVersion) {
                return (true, this.LatestRelease);
            }

            return (false, default);
        }

        public IEnumerable<ContextMenuStripItem> GetContextMenuItems() {
            if (this.LatestRelease.Version != null && this.LatestRelease.Version > Program.OverlayVersion) {
                var updateToReleaseMenuItem = new ContextMenuStripItem(string.Format(this.LatestRelease.IsPrerelease
                                                                                         ? Strings.GameServices.OverlayService.SelfUpdate_UpdateToPrereleaseMenuStripText
                                                                                         : Strings.GameServices.OverlayService.SelfUpdate_UpdateToReleaseMenuStripText,
                                                                                     this.LatestRelease.Version));

                if (!(_activeUpdateWindow is { Visible: true })) {
                    updateToReleaseMenuItem.Click += delegate { ShowReleaseSplash(this.LatestRelease, false); };
                } else {
                    updateToReleaseMenuItem.Enabled = false;
                }

                yield return updateToReleaseMenuItem;
            } else if (_availableUpdates.Length > 0 || _releaseLoadAttemptsRemaining > 0) {
                // We have releases loaded, but none of them are newer than the current version
                yield return new ContextMenuStripItem(Strings.GameServices.OverlayService.SelfUpdate_NoPendingUpdates) { Enabled = false };
            } else {
                // Seems we failed to load any releases at all
                yield return new ContextMenuStripItem(Strings.GameServices.OverlayService.SelfUpdate_PendingUpdatesQueryFailed) { Enabled = false };
            }
        }

        public void AcknowledgePendingReleases() {
            if (_availableUpdates.Length == 0) {
                return;
            }

            this.LastAcknowledgedRelease = _availableUpdates.Select(manifest => manifest.Version).Max();
        }

        private sealed class GitHubRelease {
            [JsonProperty("tag_name")]
            public string TagName { get; set; }

            [JsonProperty("draft")]
            public bool Draft { get; set; }

            [JsonProperty("prerelease")]
            public bool Prerelease { get; set; }

            [JsonProperty("body")]
            public string Body { get; set; }

            [JsonProperty("assets")]
            public GitHubReleaseAsset[] Assets { get; set; }
        }

        private sealed class GitHubReleaseAsset {
            [JsonProperty("name")]
            public string Name { get; set; }

            [JsonProperty("browser_download_url")]
            public string BrowserDownloadUrl { get; set; }

            [JsonProperty("digest")]
            public string Digest { get; set; }
        }

    }
}
