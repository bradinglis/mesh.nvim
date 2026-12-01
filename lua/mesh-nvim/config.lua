local util = require "mesh-nvim.util"

local M = {}

---@class vault_config
---@field name string
---@field dir string
---@field db? string

---@class embed_provider
---@field kind? string "onnx" (default), "openai" or "opencode-go"
---@field url? string Full embeddings endpoint (required for "openai")
---@field model? string Model id sent to the endpoint
---@field api_key? string Prefer setting this in the environment
---@field api_key_env? string Environment variable holding the key
---@field dim? number Vector dimension (probed when omitted)
---@field batch? number Inputs per request (default 64)

---@class opts
---@field vaults table<string, string|vault_config>

---@type opts
M.config = {
  vaults = {
    default = "none",
  },
  semantic = {
    enabled = true,
    limit = 20,
    group = "mixed",
    refine_line = true,
    graph_seeds = true,
    weights = nil,
    max_per_note = 2,
    max_per_author = 2,
    high_score = 0.85,
    -- Empty by default: local ONNX stays the shipped default. See
    -- docs/embeddings.md for HTTP provider examples.
    provider = {},
  },
}

---@type vault_config
M.current_vault = {
  name = "none",
  dir = "",
  db = "",
}

---@param opts? opts
function M.set_opts(opts)
  local defaults = M.config.semantic
  M.config = vim.tbl_extend("force", M.config, opts or {})
  M.config.semantic = vim.tbl_deep_extend("force", defaults, (opts and opts.semantic) or {})

  -- Export provider settings to the process environment. Rust reads them at
  -- every entry point, and libuv worker threads inherit them, so the embed
  -- thread and the search calls cannot disagree about the active model.
  local provider = M.config.semantic.provider or {}
  local provider_env = {
    kind = "MESH_EMBED_PROVIDER",
    url = "MESH_EMBED_URL",
    model = "MESH_EMBED_MODEL",
    api_key = "MESH_EMBED_API_KEY",
    api_key_env = "MESH_EMBED_API_KEY_ENV",
    dim = "MESH_EMBED_DIM",
    batch = "MESH_EMBED_BATCH",
  }
  for field, name in pairs(provider_env) do
    if provider[field] ~= nil then
      vim.env[name] = tostring(provider[field])
    end
  end

  local db_root = util.get_paths().data_dir
  vim.fn.mkdir(db_root, "p")

  local default = M.config.vaults.default
  if type(default) == "string" then
    local vault = M.config.vaults[default]
    if type(vault) == "table" then
      M.set_vault(vault.name or default, vault.dir)
    elseif type(vault) == "string" then
      M.set_vault(default, vault)
    else
      vim.notify(
        ("mesh.nvim: unknown default vault '%s'"):format(default),
        vim.log.levels.ERROR
      )
    end
  elseif type(default) == "table" then
    M.set_vault(default.name, default.dir)
  end
end

---@param name string
---@param dir string
function M.set_vault(name, dir)
  local db_root = util.get_paths().data_dir
  vim.fn.mkdir(db_root, "p")

  M.current_vault.name = name
  M.current_vault.dir = vim.fs.abspath(dir)
  M.current_vault.db = vim.fs.joinpath(db_root, name .. ".duckdb")
end

return M
