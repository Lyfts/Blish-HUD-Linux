using System;
using System.Diagnostics;
using System.IO;
using System.IO.Compression;
using System.Linq;
using System.Threading.Tasks;
using System.Windows.Forms;
using Flurl.Http;
using Humanizer;

namespace Blish_HUD.Overlay.SelfUpdater {
    internal static class SelfUpdateUtil {

        private static readonly Logger Logger = Logger.GetLogger(typeof(SelfUpdateUtil));

        private const string FILE_UNPACKZIP     = "unpack.zip";
        private const string FILE_EXE           = "Blish HUD.exe";
        private const string FILE_EXEBACKUP     = FILE_EXE + "__bak";
        private const string NEXUS_BLISH_DIR    = "blish_hud";
        private const string NEXUS_BLISH_PREFIX = NEXUS_BLISH_DIR + "/";
        private const string FILE_NEXUS_DLL     = "blish_hud_nexus.dll";
        private const string FILE_NEXUS_DLL_OLD = FILE_NEXUS_DLL + ".old";

        private const int RESTART_DELAY       = 3;
        private const int SINGLEPROCESS_DELAY = 10;

        internal static bool NexusDllUpdated      { get; private set; }
        internal static bool NexusDllUpdateFailed { get; private set; }

        // Files no longer used by Blish HUD which can be removed.
        private static readonly string[] _obsoleteFiles = new[] {
            "Blish HUD.DebugHelper.exe", // Input helper is essentially embedded now.
            "Blish HUD.pdb"              // Symbols are now embedded in the EXE.
        };

        public static (bool UpdateRelevant, bool Succeeded) TryHandleUpdate() {
            string unpackPath = Path.Combine(Path.GetDirectoryName(Application.ExecutablePath), FILE_UNPACKZIP);

            if (!File.Exists(unpackPath)) {
                return (false, false);
            }

            // Try to make sure we're the only Blish HUD instance running.
            if (!TryWaitForProcessLocks()) {
                Debug.Contingency.NotifyCoreUpdateFailed(Program.OverlayVersion, Strings.GameServices.Debug.ContingencyMessages.CoreUpdateFailed_Description_Timeout);
                return (true, false);
            }

            try {
                HandleUpdate(unpackPath);
            } catch (UnauthorizedAccessException) {
                Debug.Contingency.NotifyFileSaveAccessDenied(unpackPath, Strings.GameServices.Debug.ContingencyMessages.FileSaveAccessDenied_Action_ToUpdate);
            } catch (Exception ex) {
                // Implement retry button.
                Debug.Contingency.NotifyCoreUpdateFailed(Program.OverlayVersion, ex);
                return (true, false);
            }

            return (true, true);
        }

        private static string NormalizeEntryPath(string fullName) => fullName.Replace('\\', '/').TrimStart('/');

        private static bool HasBlishSubdirLayout(ZipArchive archive) =>
            archive.Entries.Any(entry => NormalizeEntryPath(entry.FullName).StartsWith(NEXUS_BLISH_PREFIX, StringComparison.OrdinalIgnoreCase));

        private static string GetAppRelativePath(ZipArchiveEntry entry, bool hasBlishPrefix) {
            if (string.IsNullOrWhiteSpace(entry.Name)) {
                return null;
            }

            string normalized = NormalizeEntryPath(entry.FullName);

            if (hasBlishPrefix) {
                if (!normalized.StartsWith(NEXUS_BLISH_PREFIX, StringComparison.OrdinalIgnoreCase)) {
                    return null;
                }

                normalized = normalized.Substring(NEXUS_BLISH_PREFIX.Length);
            }

            return string.IsNullOrWhiteSpace(normalized) ? null : normalized;
        }

        private static string ResolveSafePath(string rootDir, string relativePath) {
            string fullRoot = Path.GetFullPath(rootDir).TrimEnd(Path.DirectorySeparatorChar, Path.AltDirectorySeparatorChar) + Path.DirectorySeparatorChar;
            string fullPath = Path.GetFullPath(Path.Combine(rootDir, relativePath));
            if (!fullPath.StartsWith(fullRoot, StringComparison.OrdinalIgnoreCase)) {
                throw new IOException($"Archive entry '{relativePath}' resolves outside '{rootDir}'.");
            }

            return fullPath;
        }

        private static void CleanupOldNexusDlls(string applicationDir) {
            string trimmedAppDir = applicationDir.TrimEnd(Path.DirectorySeparatorChar, Path.AltDirectorySeparatorChar);
            if (!string.Equals(Path.GetFileName(trimmedAppDir), NEXUS_BLISH_DIR, StringComparison.OrdinalIgnoreCase)) {
                return;
            }

            string parentDir = Directory.GetParent(trimmedAppDir)?.FullName;
            if (string.IsNullOrEmpty(parentDir) || !Directory.Exists(parentDir)) {
                return;
            }

            foreach (string oldDll in Directory.EnumerateFiles(parentDir, FILE_NEXUS_DLL_OLD + "*")) {
                try {
                    File.SetAttributes(oldDll, FileAttributes.Normal);
                    File.Delete(oldDll);
                } catch (Exception) {
                    // May still be loaded by the running GW2 process; retry on next launch.
                }
            }
        }

        private static string ComputeSha256(Stream stream) {
            using var sha256 = System.Security.Cryptography.SHA256.Create();
            return BitConverter.ToString(sha256.ComputeHash(stream)).Replace("-", string.Empty);
        }

        private static bool IsSameFileHash(string existingPath, ZipArchiveEntry entry) {
            using var existingStream = File.OpenRead(existingPath);
            using var entryStream    = entry.Open();
            return string.Equals(ComputeSha256(existingStream), ComputeSha256(entryStream), StringComparison.OrdinalIgnoreCase);
        }

        private static void TryUpdateNexusAddonDll(ZipArchiveEntry dllEntry, string applicationDir) {
            string trimmedAppDir = applicationDir.TrimEnd(Path.DirectorySeparatorChar, Path.AltDirectorySeparatorChar);
            if (!string.Equals(Path.GetFileName(trimmedAppDir), NEXUS_BLISH_DIR, StringComparison.OrdinalIgnoreCase)) {
                return;
            }

            string parentDir = Directory.GetParent(trimmedAppDir)?.FullName;
            if (string.IsNullOrEmpty(parentDir)) {
                return;
            }

            string dllPath = Path.Combine(parentDir, FILE_NEXUS_DLL);

            try {
                if (File.Exists(dllPath) && IsSameFileHash(dllPath, dllEntry)) {
                    return;
                }

                if (File.Exists(dllPath)) {
                    string backupPath = Path.Combine(parentDir, FILE_NEXUS_DLL_OLD);
                    if (File.Exists(backupPath)) {
                        try {
                            File.SetAttributes(backupPath, FileAttributes.Normal);
                            File.Delete(backupPath);
                        } catch (Exception) {
                            backupPath = Path.Combine(parentDir, $"{FILE_NEXUS_DLL_OLD}.{DateTime.UtcNow.Ticks}");
                        }
                    }

                    File.Move(dllPath, backupPath);
                }

                WithRetry(() => dllEntry.ExtractToFile(dllPath, true));
                NexusDllUpdated = true;
                Logger.Info("Updated {dll} (takes effect on next Guild Wars 2 restart).", FILE_NEXUS_DLL);
            } catch (Exception ex) {
                NexusDllUpdateFailed = true;
                Logger.Warn(ex, "Could not update {dll}; restart Guild Wars 2 and update it manually if needed.", FILE_NEXUS_DLL);
            }
        }

        private static void HandleUpdate(string unpackPath) {
            string applicationDir = Path.GetDirectoryName(Application.ExecutablePath);

            // Remove any old files from old versions
            foreach (string fileName in _obsoleteFiles) {
                DeleteFile(Path.Combine(applicationDir, fileName));
            }

            CleanupOldNexusDlls(applicationDir);

            using (var unpackStream = File.OpenRead(unpackPath))
            using (var unpacker = new ZipArchive(unpackStream)) {
                bool hasBlishPrefix = HasBlishSubdirLayout(unpacker);

                var mappedFiles = unpacker.Entries
                    .Select(entry => (Entry: entry, RelativePath: GetAppRelativePath(entry, hasBlishPrefix)))
                    .Where(item => item.RelativePath != null
                                && !string.Equals(item.RelativePath, FILE_EXE, StringComparison.OrdinalIgnoreCase))
                    .ToList();

                var rootDirs = mappedFiles
                    .Select(item => item.RelativePath.Split(new char[] { '/' }, StringSplitOptions.RemoveEmptyEntries))
                    .Where(parts => parts.Length > 1)
                    .Select(parts => parts[0])
                    .Distinct(StringComparer.OrdinalIgnoreCase)
                    .ToList();

                var rootFiles = mappedFiles.Where(item => !item.RelativePath.Contains("/"));

                foreach (string dirName in rootDirs) {
                    DeleteDirectory(ResolveSafePath(applicationDir, dirName));
                }

                foreach (var item in rootFiles) {
                    DeleteFile(ResolveSafePath(applicationDir, item.RelativePath));
                }

                foreach (var item in mappedFiles) {
                    string filePath = ResolveSafePath(applicationDir, item.RelativePath);

                    Directory.CreateDirectory(Path.GetDirectoryName(filePath));
                    WithRetry(() => item.Entry.ExtractToFile(filePath, true));
                }

                if (hasBlishPrefix) {
                    var nexusDllEntry = unpacker.Entries.FirstOrDefault(entry =>
                        string.Equals(NormalizeEntryPath(entry.FullName), FILE_NEXUS_DLL, StringComparison.OrdinalIgnoreCase));

                    if (nexusDllEntry != null) {
                        TryUpdateNexusAddonDll(nexusDllEntry, applicationDir);
                    }
                }
            }

            DeleteFile(Path.Combine(applicationDir, FILE_EXEBACKUP));
            DeleteFile(unpackPath);
        }

        private static void DeleteFile(string filePath) {
            if (!File.Exists(filePath)) {
                return;
            }

            WithRetry(() => {
                File.SetAttributes(filePath, FileAttributes.Normal);
                File.Delete(filePath);
            });
        }

        private static void DeleteDirectory(string dirPath) {
            if (!Directory.Exists(dirPath)) {
                return;
            }

            var attributes = File.GetAttributes(dirPath);

            // Clear ReadOnly (and others) so the directory itself can be removed (OneDrive marks them read-only which was causing tons of updates to fail)
            File.SetAttributes(dirPath, FileAttributes.Directory);

            if (attributes.HasFlag(FileAttributes.ReparsePoint)) {
                // Removes symlinks/junctions without following them - OneDrive folders are reparse points too, but fail here and recurse below
                try {
                    Directory.Delete(dirPath, false);
                    return;
                } catch (IOException) { /* Not empty - fall through to a recursive delete */ }
            }

            foreach (string filePath in Directory.EnumerateFiles(dirPath)) {
                DeleteFile(filePath);
            }

            foreach (string subDirPath in Directory.EnumerateDirectories(dirPath)) {
                DeleteDirectory(subDirPath);
            }

            WithRetry(() => Directory.Delete(dirPath, false));
        }

        private static void WithRetry(Action action, int attempts = 5) {
            // Retry a few times on IO failures in case OneDrive or something is holding on too tight
            for (int attempt = 1; ; attempt++) {
                try {
                    action();
                    return;
                } catch (IOException ex) when (attempt < attempts) {
                    Logger.Warn(ex, $"Update file operation failed (attempt {attempt} of {attempts}).  Retrying...");
                    System.Threading.Thread.Sleep(250 * attempt);
                } catch (UnauthorizedAccessException ex) when (attempt < attempts) {
                    Logger.Warn(ex, $"Update file operation was denied (attempt {attempt} of {attempts}).  Retrying...");
                    System.Threading.Thread.Sleep(250 * attempt);
                }
            }
        }

        private static bool TryWaitForProcessLocks(int attempts = SINGLEPROCESS_DELAY) {
            string processName = Path.GetFileNameWithoutExtension(FILE_EXE);

            for (int attempt = 1; ; attempt++) {
                Process[] instances = Process.GetProcessesByName(processName);
                int       others    = instances.Length - 1;

                foreach (var instance in instances) {
                    instance.Dispose();
                }

                if (others <= 0) {
                    return true;
                }

                if (attempt >= attempts) {
                    Logger.Warn($"Gave up waiting on {others} other Blish HUD instance(s) to close.");
                    return false;
                }

                Logger.Warn($"Waiting on {others} other Blish HUD instance(s) to close (attempt {attempt} of {attempts}).  Retrying...");
                System.Threading.Thread.Sleep(1000);
            }
        }

        public static async Task BeginUpdate(CoreVersionManifest coreVersionManifest, IProgress<string> progress = null) {
            if (string.IsNullOrWhiteSpace(coreVersionManifest.Checksum)) {
                throw new Exception("Update failed!\nNo SHA-256 checksum was provided for this release.\nNo changes were made.");
            }

            // Download the archive
            Logger.Info($"Downloading version v{coreVersionManifest.Version} from {coreVersionManifest.Url}...");
            progress?.Report(string.Format(coreVersionManifest.IsPrerelease 
                                               ? Strings.GameServices.OverlayService.SelfUpdate_Progress_DownloadingPrereleaseArchive
                                               : Strings.GameServices.OverlayService.SelfUpdate_Progress_DownloadingReleaseArchive,
                                           coreVersionManifest.Version));
            string unpackDestination = await coreVersionManifest.Url
                                                                .WithHeader("User-Agent", $"Blish-HUD-Linux/{Program.OverlayVersion}")
                                                                .DownloadFileAsync(Path.GetDirectoryName(Application.ExecutablePath), FILE_UNPACKZIP);
            Logger.Info($"Finished downloading {unpackDestination}.");

            // Verify the checksum
            progress?.Report(Strings.GameServices.OverlayService.SelfUpdate_Progress_VerifyingChecksum);
            using var dataSha256  = System.Security.Cryptography.SHA256.Create();
            using var unpackFile  = File.OpenRead(unpackDestination);
            byte[]    rawChecksum = dataSha256.ComputeHash(unpackFile);
            string    checksum    = BitConverter.ToString(rawChecksum).Replace("-", string.Empty);

            if (!string.Equals(coreVersionManifest.Checksum, checksum, StringComparison.InvariantCultureIgnoreCase)) {
                // Checksum does not match!  Reverting back and notifying the user.
                Logger.Warn("Got {actualChecksum} instead of the expected {expectedChecksum} as the checksum!  Aborting!", checksum, coreVersionManifest.Checksum);

                unpackFile.Close();
                File.Delete(unpackDestination);

                throw new Exception("Update failed!\nDownload was invalid (checksum failed).\nNo changes were made.");
            } else {
                Logger.Info($"Found the expected checksum '{coreVersionManifest.Checksum}'.");

                // Extract out the EXE and then restart.
                progress?.Report("Extracting new executable...");

                string currentPath = Path.GetDirectoryName(Application.ExecutablePath);
                string currentName = Path.GetFileName(Application.ExecutablePath);

                unpackFile.Position = 0;

                using (var unpacker = new ZipArchive(unpackFile, ZipArchiveMode.Read, leaveOpen: true)) {
                    bool hasBlishPrefix = HasBlishSubdirLayout(unpacker);
                    var exeEntry = unpacker.Entries.FirstOrDefault(entry =>
                        string.Equals(GetAppRelativePath(entry, hasBlishPrefix), FILE_EXE, StringComparison.OrdinalIgnoreCase));

                    if (exeEntry == null) {
                        unpackFile.Close();
                        File.Delete(unpackDestination);
                        throw new Exception("Update failed!\nRelease archive did not contain Blish HUD.exe.\nNo changes were made.");
                    }

                    string exeBackupPath = Path.Combine(currentPath, FILE_EXEBACKUP);

                    if (File.Exists(exeBackupPath)) {
                        File.Delete(exeBackupPath);
                    }

                    File.Move(Path.Combine(currentPath, currentName), exeBackupPath);
                    exeEntry.ExtractToFile(Path.Combine(currentPath, currentName), true);
                }

                unpackFile.Close();

                if (progress != null) {
                    for (int i = RESTART_DELAY; i > 0; i--) {
                        progress.Report(string.Format(Strings.GameServices.OverlayService.SelfUpdate_Progress_RestartingIn, TimeSpan.FromSeconds(i).Humanize()));
                        await Task.Delay(1000);
                    }

                    progress.Report(Strings.GameServices.OverlayService.SelfUpdate_Progress_Restarting);
                }

                GameService.Overlay.Restart();
            }
        }

    }
}
