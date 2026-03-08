import { invoke } from '@tauri-apps/api/core';

import type { CommandArgs, CommandName, CommandResult } from '$lib/types/commands';

export async function invokeCommand<K extends CommandName>(
  command: K,
  ...args: CommandArgs<K> extends undefined ? [] : [CommandArgs<K>]
): Promise<CommandResult<K>> {
  const payload = args[0];
  return invoke<CommandResult<K>>(command, payload);
}
