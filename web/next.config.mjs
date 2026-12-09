import { mkdirSync, writeFileSync } from "node:fs";
class ClientEvidencePlugin {
  apply(compiler) {
    compiler.hooks.done.tap("ClientEvidence", (stats) => {
      mkdirSync("evidence", { recursive: true });
      writeFileSync(
        "evidence/webpack-client.json",
        JSON.stringify(
          stats.toJson({
            all: false,
            assets: true,
            chunks: true,
            chunkModules: true,
            modules: true,
            nestedModules: true,
            ids: true,
            cachedModules: true,
            cachedAssets: true,
            groupModulesByCacheStatus: false,
            groupModulesByType: false,
            groupModulesByAttributes: false,
            groupModulesByLayer: false,
            groupAssetsByEmitStatus: false,
            assetsSpace: Infinity,
            modulesSpace: Infinity,
            chunkModulesSpace: Infinity,
            nestedModulesSpace: Infinity,
          }),
        ),
      );
    });
  }
}
const config = {
  output: "export",
  trailingSlash: true,
  poweredByHeader: false,
  webpack(config, { isServer }) {
    if (!isServer) config.plugins.push(new ClientEvidencePlugin());
    return config;
  },
};
export default config;
