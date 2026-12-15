import { BackupExtensionAbility, BundleVersion } from "@kit.CoreFileKit";
import { Logger } from "../utils/Logger";

export default class EntryBackupAbility extends BackupExtensionAbility {
  async onBackup(): Promise<void> {
    Logger.info("EntryBackupAbility onBackup completed");
    await Promise.resolve();
  }

  async onRestore(bundleVersion: BundleVersion): Promise<void> {
    Logger.info(`EntryBackupAbility onRestore completed: ${JSON.stringify(bundleVersion)}`);
    await Promise.resolve();
  }
}
