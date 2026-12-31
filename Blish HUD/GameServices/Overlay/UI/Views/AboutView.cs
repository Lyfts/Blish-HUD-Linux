using Blish_HUD.Graphics.UI;
using System;
using System.Diagnostics;
using System.IO;
using System.Text;
using Blish_HUD.Content;
using Blish_HUD.Controls;
using Blish_HUD.Overlay.UI.Presenters;
using Microsoft.Xna.Framework;
using Microsoft.Xna.Framework.Graphics;

namespace Blish_HUD.Overlay.UI.Views {
    public class AboutView : View {

        protected override void Build(Container buildPanel) {
            _ = new Image(AsyncTexture2D.FromAssetId(1025164)) {
                SpriteEffects = SpriteEffects.FlipHorizontally | SpriteEffects.FlipVertically,
                Location      = new Point(buildPanel.Width - 969, buildPanel.Height - 220),
                ClipsBounds   = false,
                Parent        = buildPanel
            };

            var infoPanel = new Panel() {
                Width  = buildPanel.Width,
                Height = 32,
                Bottom = buildPanel.Bottom,
                Parent = buildPanel
            };

            var aboutPanel = new Panel() {
                ShowBorder = true,
                Width      = buildPanel.Width,
                Height     = buildPanel.Height - infoPanel.Height,
                Parent     = buildPanel,
                CanScroll  = true,
            };

            #region "Love Message"

            var lovePanel = new Panel() {
                Size   = new Point(aboutPanel.Width - 128, 128),
                Left   = (aboutPanel.Width / 2) - ((aboutPanel.Width - 128) / 3) - 24,
                Parent = aboutPanel,
            };

            var heart = new Image(AsyncTexture2D.FromAssetId(156127)) {
                Size     = new Point(64, 64),
                Location = new Point(0,  lovePanel.Height / 2 - 32),
                Parent   = lovePanel
            };

            _ = new Label() {
                Font              = GameService.Content.DefaultFont16,
                Text              = Strings.GameServices.OverlayService.AboutLoveMessage,
                AutoSizeWidth     = true,
                Height            = lovePanel.Height,
                Left              = heart.Right,
                VerticalAlignment = VerticalAlignment.Middle,
                StrokeText        = true,
                Parent            = lovePanel
            };

            #endregion

            #region "Discord Callout"

            var discordSection = new Image(GameService.Content.GetTexture("views/about/section-splitter")) {
                Parent          = aboutPanel,
                Width           = aboutPanel.Width - 64,
                Left            = 8,
                Height          = 16,
                Top             = lovePanel.Bottom,
                Opacity = 0.5f
            };

            var discordNote = new FormattedLabelBuilder()
                             .CreatePart(Strings.GameServices.OverlayService.About_DiscordCallToAction1, b => b.SetFontSize(ContentService.FontSize.Size16))
                             .CreatePart(Strings.GameServices.OverlayService.About_DiscordCallToAction2, b => b.SetFontSize(ContentService.FontSize.Size16).SetTextColor(Color.FromNonPremultiplied(88, 101, 242, 255)).MakeBold())
                             .CreatePart(Strings.GameServices.OverlayService.About_DiscordCallToAction3, b => b.SetFontSize(ContentService.FontSize.Size16))
                             .SetWidth((int)(discordSection.Width * 0.5f) - 48)
                             .AutoSizeHeight()
                             .SetHorizontalAlignment(HorizontalAlignment.Center)
                             .Wrap()
                             .Build();

            discordNote.Top    = discordSection.Bottom + 8;
            discordNote.Left   = discordSection.Left + 48;
            discordNote.Parent = aboutPanel;

            var callToAction = new Label() {
                Font                = GameService.Content.DefaultFont16,
                Text                = Strings.GameServices.OverlayService.About_DiscordCallToAction_Question,
                Top                 = discordNote.Top - 4,
                Width               = discordNote.Width,
                AutoSizeHeight      = true,
                Left                = discordNote.Right + 32,
                HorizontalAlignment = HorizontalAlignment.Center,
                VerticalAlignment   = VerticalAlignment.Top,
                StrokeText          = true,
                Parent              = aboutPanel
            };

            var discordBttn = new StandardButton() {
                Text   = Strings.GameServices.OverlayService.About_DiscordCallToAction_Button,
                Left   = callToAction.Left + callToAction.Width / 2 - 85,
                Top    = callToAction.Bottom,
                Width  = 170,
                Parent = aboutPanel
            };

            discordBttn.Click += (s, e) => Process.Start("https://link.blishhud.com/discord");

            var bottomDiscordSection = new Image(GameService.Content.GetTexture("views/about/section-splitter")) {
                Parent  = aboutPanel,
                Width   = aboutPanel.Width - 64,
                Left    = 8,
                Height  = 16,
                Top     = discordNote.Bottom + 8,
                Opacity = 0.5f
            };

            int fadeTop    = discordSection.Top       + discordSection.Height       / 2;
            int fadeBottom = bottomDiscordSection.Top + bottomDiscordSection.Height / 2;

            var leftFade = new Image(AsyncTexture2D.FromAssetId(156044)) {
                Width         = bottomDiscordSection.Width / 2,
                Left          = bottomDiscordSection.Left,
                Top           = fadeTop,
                ZIndex        = -1,
                Height        = fadeBottom - fadeTop,
                Parent        = aboutPanel,
                SpriteEffects = SpriteEffects.FlipHorizontally,
                Opacity       = 0.4f
            };

            _ = new Image(AsyncTexture2D.FromAssetId(156044)) {
                Width   = bottomDiscordSection.Width / 2,
                Left    = leftFade.Right,
                Top     = fadeTop,
                ZIndex  = -1,
                Height  = fadeBottom - fadeTop,
                Parent  = aboutPanel,
                Opacity = 0.4f
            };

            #endregion

            #region "Available Updates"

            var update = GameService.Overlay.OverlayUpdateHandler.GetUpdateAvailable();

            if (update.Available) {
                _ = new Label() {
                    Parent = aboutPanel,
                    Top = bottomDiscordSection.Bottom,
                    Text = $"An update to Blish HUD v{update.NewManifest.Version} is available!",
                    HorizontalAlignment = HorizontalAlignment.Center,
                    VerticalAlignment = VerticalAlignment.Middle,
                    Left = 0,
                    TextColor = Color.Orange,
                    Width = aboutPanel.Width,
                    Height = 50
                };

                var updateButton = new StandardButton() {
                    Text = $"Update Blish HUD",
                    Width = 164,
                    Parent = aboutPanel
                };
                updateButton.Location = new Point(
                    aboutPanel.Width / 2 - updateButton.Width / 2,
                    bottomDiscordSection.Bottom + 45
                );

                updateButton.Click += (s, e) => {
                    GameService.Overlay.OverlayUpdateHandler.ShowReleaseSplash(update.NewManifest, false);
                };
            } else {
                _ = new Label() {
                    Parent = aboutPanel,
                    Top = bottomDiscordSection.Bottom,
                    Text = "You are running the latest version of Blish HUD.",
                    HorizontalAlignment = HorizontalAlignment.Center,
                    VerticalAlignment = VerticalAlignment.Middle,
                    Left = 0,
                    Width = aboutPanel.Width,
                    Height = 90
                };
            }

            var updateSectionSplitter = new Image(GameService.Content.GetTexture("views/about/section-splitter")) {
                Parent = aboutPanel,
                Width = aboutPanel.Width - 64,
                Left = 8,
                Height = 16,
                Top = fadeBottom + 90,
                Opacity = 0.25f
            };

            #endregion

            #region "Fork Changelog"

            int nextSectionTop = updateSectionSplitter.Bottom + 16;
            string changelogText = LoadForkChangelog();

            if (!string.IsNullOrWhiteSpace(changelogText)) {
                var changelogHeading = new Label() {
                    Font                = GameService.Content.DefaultFont16,
                    Text                = "Linux / Nexus Fork Changelog",
                    TextColor           = ContentService.Colors.Chardonnay,
                    Top                 = nextSectionTop,
                    Width               = aboutPanel.Width - 32,
                    Left                = 8,
                    AutoSizeHeight      = true,
                    StrokeText          = true,
                    HorizontalAlignment = HorizontalAlignment.Center,
                    Parent              = aboutPanel
                };

                var changelogPanel = new FlowPanel() {
                    FlowDirection    = ControlFlowDirection.SingleTopToBottom,
                    HeightSizingMode = SizingMode.AutoSize,
                    Width            = aboutPanel.Width - 64,
                    Left             = 24,
                    Top              = changelogHeading.Bottom + 8,
                    Parent           = aboutPanel
                };

                PopulateChangelogPanel(changelogPanel, changelogText);

                var changelogSplitter = new Image(GameService.Content.GetTexture("views/about/section-splitter")) {
                    Parent  = aboutPanel,
                    Width   = aboutPanel.Width - 64,
                    Left    = 8,
                    Height  = 16,
                    Top     = changelogPanel.Bottom + 16,
                    Opacity = 0.25f
                };

                nextSectionTop = changelogSplitter.Bottom + 16;
            }

            #endregion

            var gw2CopyrightStatement = new Label() {
                Font                = GameService.Content.DefaultFont16,
                Text                = string.Format(Strings.GameServices.OverlayService.AboutAnetNotice, DateTime.Now.Year),
                AutoSizeHeight      = true,
                Width               = aboutPanel.Width - 24,
                StrokeText          = true,
                HorizontalAlignment = HorizontalAlignment.Center,
                VerticalAlignment   = VerticalAlignment.Top,
                Parent              = aboutPanel
            };

            gw2CopyrightStatement.Top = Math.Max(aboutPanel.Height - 48 - gw2CopyrightStatement.Height, nextSectionTop);

            #region "Software Licenses"

            var thirdPartySoftwareHeading = new Label() {
                Font                = GameService.Content.DefaultFont16,
                Text                = Strings.GameServices.OverlayService.AboutThirdPartySoftwareHeading,
                Top                 = gw2CopyrightStatement.Bottom + 64,
                Width               = aboutPanel.Width,
                StrokeText          = true,
                HorizontalAlignment = HorizontalAlignment.Center,
                VerticalAlignment   = VerticalAlignment.Top,
                Parent              = aboutPanel,
            };

            var thirdPartySoftwareStatement = new Label() {
                Font                = GameService.Content.DefaultFont14,
                Text                = Strings.GameServices.OverlayService.AboutThirdPartySoftware,
                AutoSizeHeight      = true,
                Top                 = thirdPartySoftwareHeading.Bottom + 32,
                Width               = aboutPanel.Width,
                Left                = 24,
                StrokeText          = false,
                HorizontalAlignment = HorizontalAlignment.Left,
                VerticalAlignment   = VerticalAlignment.Top,
                Parent              = aboutPanel,
            };

            #endregion

            var version = new Label() {
                AutoSizeHeight      = true,
                Width               = infoPanel.Width,
                Text                = $"{Strings.Common.BlishHUD} v{Program.OverlayVersion.BaseAndPrerelease()}",
                BasicTooltipText    = $"v{Program.OverlayVersion}",
                Font                = GameService.Content.DefaultFont14,
                HorizontalAlignment = HorizontalAlignment.Right,
                StrokeText          = true,
                ClipsBounds         = false,
                Parent              = infoPanel
            };

            var mumbleConnection = new ViewContainer() {
                Size   = new Point(128, 20),
                Left   = 8,
                Parent = infoPanel
            };

            var arcdpsBridgeConnection = new ViewContainer() {
                Size   = new Point(128, 20),
                Left   = mumbleConnection.Right,
                Parent = infoPanel
            };

            mumbleConnection.Show(new ConnectionStatusView().WithPresenter(new ConnectionStatusPresenter(() => Strings.GameServices.OverlayService.ConnectionStatus_Mumble_Name,
                                                                                                         () => GameService.Gw2Mumble.IsAvailable,
                                                                                                         () => GameService.Gw2Mumble.IsAvailable
                                                                                                                   ? string.Format(Strings.GameServices.OverlayService.ConnectionStatus_Mumble_Connected, GameService.Gw2Mumble.CurrentMumbleMapName)
                                                                                                                   : string.Format(Strings.GameServices.OverlayService.ConnectionStatus_Mumble_Disconnected, GameService.Gw2Mumble.CurrentMumbleMapName))));

            arcdpsBridgeConnection.Show(new ConnectionStatusView().WithPresenter(new ConnectionStatusPresenter(() => Strings.GameServices.OverlayService.ConnectionStatus_ArcDPSBridge_Name,
                                                                                                               () => GameService.ArcDps.Running,
                                                                                                               () => GameService.ArcDps.Running
                                                                                                                         ? Strings.GameServices.OverlayService.ConnectionStatus_ArcDPSBridge_Connected
                                                                                                                         : Strings.GameServices.OverlayService.ConnectionStatus_ArcDPSBridge_Disconnected)));
        }

        private static string LoadForkChangelog() {
            try {
                string changelogPath = Path.Combine(Path.GetDirectoryName(System.Windows.Forms.Application.ExecutablePath), "CHANGELOG.md");
                if (File.Exists(changelogPath)) {
                    return File.ReadAllText(changelogPath);
                }
            } catch (Exception) {
                // Fall back to latest release changelog below.
            }

            return GameService.Overlay.OverlayUpdateHandler.LatestRelease.Changelog;
        }

        private static void PopulateChangelogPanel(FlowPanel panel, string markdown) {
            var bodyBuffer = new StringBuilder();

            void FlushBody() {
                string text = bodyBuffer.ToString().Trim();
                bodyBuffer.Clear();
                if (string.IsNullOrEmpty(text)) {
                    return;
                }

                _ = new Label() {
                    AutoSizeHeight = true,
                    Width          = panel.Width - 16,
                    WrapText       = true,
                    Text           = text,
                    Font           = GameService.Content.DefaultFont14,
                    Parent         = panel
                };
            }

            foreach (string rawLine in markdown.Replace("\r\n", "\n").Split('\n')) {
                string line = rawLine.TrimEnd();
                if (line.StartsWith("# ")) {
                    // Skip top-level document title; AboutView already displays the section heading.
                    continue;
                }

                if (line.StartsWith("##")) {
                    FlushBody();
                    bool isVersionHeading = !line.StartsWith("###");
                    _ = new Label() {
                        AutoSizeHeight = true,
                        Width          = panel.Width - 16,
                        WrapText       = true,
                        Text           = (panel.Children.Count > 0 ? "\n" : string.Empty) + line.TrimStart('#', ' '),
                        TextColor      = isVersionHeading ? ContentService.Colors.Chardonnay : Color.White,
                        Font           = isVersionHeading ? GameService.Content.DefaultFont16 : GameService.Content.DefaultFont14,
                        StrokeText     = isVersionHeading,
                        Parent         = panel
                    };
                } else {
                    bodyBuffer.AppendLine(line);
                }
            }

            FlushBody();
        }
    }
}
