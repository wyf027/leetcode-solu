// Run inside functions.exec after supplying `batch` as 02-00000_02-00000.
if (!/^02-\d{5}_02-\d{5}$/.test(batch)) throw new Error(`Invalid batch: ${batch}`);

async function shell(cmd, max_output_tokens) {
  let result = await tools.exec_command({ cmd, max_output_tokens, login: false, yield_time_ms: 30000 });
  let output = result.output;
  while (result.session_id) {
    result = await tools.write_stdin({ session_id: result.session_id, chars: "", yield_time_ms: 5000, max_output_tokens });
    output += result.output;
  }
  return { exitCode: result.exit_code, output };
}

const result = await shell(`cat work/scenes_${batch}.json`, 23000);
if (result.exitCode !== 0) throw new Error(`Scene read failed for ${batch}: ${result.output}`);
const { shared_prompt, scenes } = JSON.parse(result.output);
const firstImageId = scenes[0][0];
const lastImageId = scenes.at(-1)[0];
if (`${firstImageId}_${lastImageId}` !== batch) throw new Error(`Mismatched scene range: ${batch}`);

const list = await shell("rg --files work 待审底图 -g 'asset_02-*.json' -g 'approved_02-*.json' -g '02-*.png'", 35000);
if (list.exitCode !== 0 && list.exitCode !== 1) throw new Error(`Asset check failed for ${batch}: ${list.output}`);
const available = new Set(list.output.match(/02-\d{5}/g) ?? []);
const running = scenes.filter(([id]) => !available.has(id)).map(async ([id, caption, scene_prompt]) => {
  const response = await tools.image_gen__imagegen({
    prompt: `${shared_prompt}\n\n${scene_prompt}`,
    transparent_background: false,
  });
  const generated_path = response.output_hint?.match(/\/Users\/[^\s]+\.png/)?.[0];
  if (!generated_path || !response.image_url) throw new Error(`${id}: ${response.output_hint}`);
  const asset = { image_id: id, caption, scene_prompt, generated_path };
  const lines = JSON.stringify(asset, null, 2).split("\n").map((line) => `+${line}`).join("\n");
  const saved = await tools.apply_patch(
    `*** Begin Patch\n*** Add File: work/asset_${id}.json\n${lines}\n*** End Patch`,
  );
  if (saved?.isError) throw new Error(`${id}: ${JSON.stringify(saved.content)}`);
  return id;
});

text({ batch, generating: running.length, alreadyAvailable: scenes.length - running.length });
if (running.length > 0) await yield_control();
for (const outcome of await Promise.allSettled(running)) {
  text(outcome.status === "fulfilled" ? outcome.value : String(outcome.reason));
}
