import { loadSchemaSync } from "@graphql-tools/load";
import { GraphQLFileLoader } from "@graphql-tools/graphql-file-loader";
import { fileURLToPath } from "node:url";
import { join } from "node:path";

const root = fileURLToPath(new URL("../", import.meta.url));
const output =
  process.env.KANADE_CODEGEN_OUTPUT ?? join(root, "web/generated/recording");
export default {
  schema: loadSchemaSync(join(root, "graphql/schema.graphql"), {
    loaders: [new GraphQLFileLoader()],
  }),
  documents: join(root, "web/graphql/*.graphql"),
  generates: {
    [join(output, "schema.ts")]: {
      plugins: ["typescript-operations"],
    },
    [join(output, "recordings.ts")]: {
      preset: "import-types",
      presetConfig: { typesPath: "./schema" },
      plugins: ["typescript-generic-sdk"],
      config: { documentMode: "plainString" },
    },
  },
  config: {
    useTypeImports: true,
    enumType: "const",
    skipTypename: true,
    avoidOptionals: true,
    inputMaybeValue: "T | null",
    strictScalars: true,
    scalars: { ID: { input: "string", output: "string" } },
  },
};
