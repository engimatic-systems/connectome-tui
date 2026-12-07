// Test-only probe for the shared 0.27.1 command dispatcher.
import {readFileSync} from 'node:fs';
Bun.plugin({
  name: "capture-command-input",
  setup(builder) {
    builder.onLoad({filter: /\/connectome-host\/src\/commands\.ts$/}, ({path}) => {
      const source = readFileSync(path, "utf8");
      const marker = "  const cmd = parseCommand(command).name;";
      if (source.split(marker).length !== 2) throw Error("Pinned dispatch probe moved");
      return {loader: "ts", contents: source.replace(marker,
        '  require("node:fs").appendFileSync(process.env.COMMAND_LOG,JSON.stringify(command)+"\\n");\n' + marker)};
    });
  }
});
