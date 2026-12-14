local M = {}

local SECRET_NAME = "anthropic-api-key"
local SECRET_FALLBACK = vim.fn.expand("~/.config/dotfiles/bin/secret")
local STATE_FILE = vim.fn.stdpath("state") .. "/autocomplete.json"
local LOG_FILE = vim.fn.stdpath("log") .. "/autocomplete.log"
local API = "https://api.anthropic.com/v1"
local API_VERSION = "2023-06-01"

local ENGINES = {
  { id = "supermaven", label = "Supermaven", detail = "free, fastest" },
  { id = "haiku", family = "haiku", version = "5.5", label = "Claude Haiku 5.5", model = "claude-haiku-5-5" },
  { id = "sonnet", family = "sonnet", version = "5.5", label = "Claude Sonnet 5.5", model = "claude-sonnet-5-5" },
  { id = "opus", family = "opus", version = "5.5", label = "Claude Opus 5.5", model = "claude-opus-5-5" },
  { id = "fable", family = "fable", version = "5.2", label = "Claude Fable 5.2", model = "claude-fable-5-2" },
  { id = "off", label = "Off", detail = "no inline completion" },
}

local OFF_WORDS = { off = true, none = true, disable = true }
local COMMANDS = { "supermaven", "claude", "haiku", "sonnet", "opus", "fable", "off", "model", "key", "test", "status", "log", "help" }

local current = "supermaven"
local listeners = {}

local function log(level, message)
  vim.fn.mkdir(vim.fn.fnamemodify(LOG_FILE, ":h"), "p")
  local file = io.open(LOG_FILE, "a")
  if file then
    file:write(string.format("%s [%s] %s\n", os.date("%Y-%m-%d %H:%M:%S"), level, message))
    file:close()
  end
end

local function notify(message, level)
  level = level or vim.log.levels.INFO
  local name = level >= vim.log.levels.ERROR and "ERROR" or level == vim.log.levels.WARN and "WARN" or "INFO"
  log(name, (message:gsub("\n", " | ")))
  vim.schedule(function()
    vim.notify(message, level, { title = "Autocomplete" })
    for listener in pairs(listeners) do
      pcall(listener, message, level)
    end
  end)
end

local function mask(key)
  return "sk-…" .. key:sub(-4)
end

local function find_engine(id)
  for _, engine in ipairs(ENGINES) do
    if engine.id == id then
      return engine
    end
  end
end

local function claude_engines()
  return vim.tbl_filter(function(engine)
    return engine.model ~= nil
  end, ENGINES)
end

local function is_claude(id)
  local engine = find_engine(id)
  return engine ~= nil and engine.model ~= nil
end

local function distance(a, b)
  local previous = {}
  for j = 0, #b do
    previous[j] = j
  end
  for i = 1, #a do
    local row = { [0] = i }
    for j = 1, #b do
      local cost = a:sub(i, i) == b:sub(j, j) and 0 or 1
      row[j] = math.min(previous[j] + 1, row[j - 1] + 1, previous[j - 1] + cost)
    end
    previous = row
  end
  return previous[#b]
end

local function suggest(word, candidates)
  local best, best_score
  for _, candidate in ipairs(candidates) do
    local score = distance(word, candidate)
    if not best_score or score < best_score then
      best, best_score = candidate, score
    end
  end
  if best_score and best_score <= math.max(2, math.floor(#word / 3)) then
    return best
  end
end

local function families()
  return vim.tbl_map(function(engine)
    return engine.family
  end, claude_engines())
end

local function normalize_version(text)
  local digits = text:gsub("[^%d]", "")
  if digits == "" then
    return nil
  end
  if text:find("[%.%-_ ]") then
    local major, minor = text:match("(%d+)[%.%-_ ]+(%d+)")
    if major then
      return major .. "." .. minor
    end
    return digits
  end
  if #digits == 1 then
    return digits
  end
  return digits:sub(1, 1) .. "." .. digits:sub(2)
end

local function newest(list)
  table.sort(list, function(a, b)
    local am, an = a.version:match("(%d+)%.(%d+)")
    local bm, bn = b.version:match("(%d+)%.(%d+)")
    if tonumber(am) ~= tonumber(bm) then
      return tonumber(am) > tonumber(bm)
    end
    return tonumber(an) > tonumber(bn)
  end)
  return list[1]
end

--- @name resolve_model
--- @description Turns loose model text such as "opus5.5", "Opus 5.5", "claude-opus-5-5" or "OPUS" into a Claude engine, picking the newest version when none is given.
--- @example local engine, used = resolve_model({ "opus", "5.5", "sk-ant-..." }) -- engine.id == "opus", used == 2
local function resolve_model(words)
  local index = 1
  if words[index] and words[index]:lower() == "claude" then
    index = index + 1
  end
  if not words[index] then
    return find_engine("haiku"), index - 1
  end

  local text = words[index]:lower():gsub("^claude[%-_ ]*", "")
  local used = index
  local next_word = words[index + 1]
  if not text:find("%d") and next_word and next_word:match("^%d+[%.%-_]?%d*$") then
    text = text .. " " .. next_word
    used = index + 1
  end

  local family, rest = text:match("^%W*(%a+)(.*)$")
  if not family then
    return nil, 0, "Could not read a model name from '" .. text .. "'"
  end

  local matches = vim.tbl_filter(function(engine)
    return engine.family == family
  end, claude_engines())
  if #matches == 0 then
    local hint = suggest(family, families())
    return nil,
      0,
      "Unknown model '" .. family .. "'" .. (hint and (". Did you mean " .. hint .. "?") or "") .. " Known: " .. table.concat(
        families(),
        ", "
      )
  end

  local version = normalize_version(rest)
  if not version then
    return newest(matches), used
  end
  for _, engine in ipairs(matches) do
    if engine.version == version then
      return engine, used
    end
  end
  if not version:find("%.") then
    local same_major = vim.tbl_filter(function(engine)
      return vim.startswith(engine.version, version .. ".")
    end, matches)
    if #same_major > 0 then
      return newest(same_major), used
    end
  end
  local known = table.concat(
    vim.tbl_map(function(engine)
      return engine.version
    end, matches),
    ", "
  )
  return nil, 0, "Unknown version " .. version .. " for " .. family .. ". Known: " .. known
end

local function read_state()
  local file = io.open(STATE_FILE, "r")
  if not file then
    return nil
  end
  local ok, data = pcall(vim.json.decode, file:read("*a"))
  file:close()
  return ok and type(data) == "table" and data.engine or nil
end

local function write_state(engine)
  vim.fn.mkdir(vim.fn.fnamemodify(STATE_FILE, ":h"), "p")
  local file = io.open(STATE_FILE, "w")
  if file then
    file:write(vim.json.encode({ engine = engine }))
    file:close()
  end
end

local cached_secret

local function secret_command()
  if vim.fn.executable("secret") == 1 then
    return "secret"
  end
  if vim.fn.executable(SECRET_FALLBACK) == 1 then
    return SECRET_FALLBACK
  end
end

local function read_secret()
  if cached_secret ~= nil then
    return cached_secret or nil
  end
  local command = secret_command()
  if not command then
    cached_secret = false
    return nil
  end
  local result = vim.system({ command, "get", SECRET_NAME }, { text = true }):wait()
  local key = result.code == 0 and vim.trim(result.stdout or "") or ""
  cached_secret = key ~= "" and key or false
  return cached_secret or nil
end

--- @name anthropic_key
--- @description Returns the Anthropic API key from ANTHROPIC_API_KEY or the `secret` store entry anthropic-api-key (cached).
--- @example local key = require("config.autocomplete").anthropic_key()
function M.anthropic_key()
  local key = vim.env.ANTHROPIC_API_KEY
  if key and key ~= "" then
    return key
  end
  return read_secret()
end

local function key_source()
  if vim.env.ANTHROPIC_API_KEY and vim.env.ANTHROPIC_API_KEY ~= "" then
    return "$ANTHROPIC_API_KEY"
  end
  if read_secret() then
    return "secret " .. SECRET_NAME
  end
  return nil
end

local function save_key(key)
  local command = secret_command()
  if not command then
    notify("The secret command was not found on PATH or at " .. SECRET_FALLBACK, vim.log.levels.ERROR)
    return false
  end
  local result = vim.system({
    command,
    "set",
    SECRET_NAME,
    "--env",
    "ANTHROPIC_API_KEY",
    "--description",
    "Neovim inline autocomplete (:autocomplete)",
  }, { stdin = key, text = true }):wait()
  if result.code ~= 0 then
    notify("Saving the key with secret failed: " .. vim.trim(result.stderr or ""), vim.log.levels.ERROR)
    return false
  end
  cached_secret = key
  if not key:match("^sk%-ant%-") then
    notify("Saved key " .. mask(key) .. ", but it does not start with sk-ant-. Run :autocomplete test", vim.log.levels.WARN)
  else
    notify("Saved API key " .. mask(key) .. " as secret " .. SECRET_NAME)
  end
  return true
end

local function load_plugin(name)
  require("lazy").load({ plugins = { name } })
end

local function supermaven_running()
  if not package.loaded["supermaven-nvim"] then
    return false
  end
  local ok, api = pcall(require, "supermaven-nvim.api")
  return ok and api.is_running()
end

local function stop_supermaven()
  if package.loaded["supermaven-nvim"] and supermaven_running() then
    require("supermaven-nvim.api").stop()
    log("INFO", "Supermaven stopped")
  end
end

local function start_supermaven()
  load_plugin("supermaven-nvim")
  if not supermaven_running() then
    require("supermaven-nvim.api").start()
  end
  log("INFO", "Supermaven running: " .. tostring(supermaven_running()))
end

local function set_minuet_trigger(enabled)
  for _, buf in ipairs(vim.api.nvim_list_bufs()) do
    if vim.api.nvim_buf_is_loaded(buf) then
      vim.b[buf].minuet_virtual_text_auto_trigger = enabled
    end
  end
end

local function stop_minuet()
  if package.loaded["minuet"] then
    set_minuet_trigger(false)
    require("minuet.virtualtext").action.dismiss()
    log("INFO", "minuet auto trigger disabled")
  end
end

local function start_minuet(model)
  load_plugin("minuet-ai.nvim")
  local config = require("minuet").config
  config.provider = "claude"
  config.provider_options.claude.model = model
  set_minuet_trigger(true)
  log("INFO", "minuet provider=claude model=" .. model)
end

local function apply(id, quiet)
  local engine = find_engine(id)
  if not engine then
    notify("Unknown engine: " .. id .. ". Run :autocomplete help", vim.log.levels.ERROR)
    return
  end

  if engine.model and not M.anthropic_key() then
    notify("No Anthropic API key. Use :autocomplete " .. engine.id .. " <key>", vim.log.levels.ERROR)
    return
  end

  local previous = current
  local ok, err = pcall(function()
    if engine.id == "supermaven" then
      stop_minuet()
      start_supermaven()
    elseif engine.model then
      stop_supermaven()
      start_minuet(engine.model)
    else
      stop_supermaven()
      stop_minuet()
    end
  end)
  if not ok then
    notify("Switching to " .. engine.label .. " failed: " .. tostring(err), vim.log.levels.ERROR)
    return
  end

  current = engine.id
  write_state(current)
  log("INFO", "engine " .. previous .. " -> " .. current .. (quiet and " (restored)" or ""))
  if not quiet then
    notify("Using " .. engine.label)
  end
end

local function curl(args, key, callback)
  local headers = "x-api-key: " .. key .. "\nanthropic-version: " .. API_VERSION .. "\ncontent-type: application/json\n"
  local command = vim.list_extend({ "curl", "-sS", "--max-time", "20", "-H", "@-", "-w", "\n%{http_code}" }, args)
  local started = vim.uv.hrtime()
  vim.system(command, { stdin = headers, text = true }, vim.schedule_wrap(function(result)
    local elapsed = math.floor((vim.uv.hrtime() - started) / 1e6)
    local body, code = (result.stdout or ""):match("^(.*)\n(%d+)$")
    local ok, data = pcall(vim.json.decode, body or "")
    callback({
      code = tonumber(code) or 0,
      data = ok and data or nil,
      error = result.code ~= 0 and vim.trim(result.stderr or "") or nil,
      elapsed = elapsed,
    })
  end))
end

local function api_error(response)
  if response.error then
    return response.error
  end
  local detail = response.data and response.data.error and response.data.error.message
  return "HTTP " .. response.code .. (detail and (": " .. detail) or "")
end

local function ping(engine, key)
  log("INFO", "test: pinging " .. engine.model)
  local body = vim.json.encode({
    model = engine.model,
    max_tokens = 16,
    messages = { { role = "user", content = "Reply with exactly the word: pong" } },
  })
  curl({ "-X", "POST", "--data-binary", body, API .. "/messages" }, key, function(response)
    if response.code ~= 200 then
      return notify("Ping to " .. engine.model .. " failed. " .. api_error(response), vim.log.levels.ERROR)
    end
    local reply = response.data.content and response.data.content[1] and response.data.content[1].text or ""
    local usage = response.data.usage or {}
    notify(
      string.format(
        "Ping OK: %s replied %q in %d ms (%s in / %s out tokens)",
        engine.model,
        vim.trim(reply),
        response.elapsed,
        tostring(usage.input_tokens or "?"),
        tostring(usage.output_tokens or "?")
      )
    )
  end)
end

local function check_models(models, key, done)
  local results, pending = {}, #models
  for _, engine in ipairs(models) do
    curl({ API .. "/models/" .. engine.model }, key, function(response)
      results[engine.model] = response
      log("INFO", "test: GET /models/" .. engine.model .. " -> " .. api_error(response) .. " in " .. response.elapsed .. " ms")
      pending = pending - 1
      if pending == 0 then
        done(results)
      end
    end)
  end
end

local function test(words)
  log("INFO", "test: started" .. (#words > 0 and (" for '" .. table.concat(words, " ") .. "'") or ""))
  local problems = {}

  local target
  if #words > 0 then
    local engine, _, err = resolve_model(words)
    if not engine then
      return notify("Test failed: " .. err, vim.log.levels.ERROR)
    end
    target = engine
  elseif is_claude(current) then
    target = find_engine(current)
  end

  local seen = {}
  for _, engine in ipairs(claude_engines()) do
    if not engine.model:match("^claude%-%l+%-%d+%-%d+$") then
      table.insert(problems, "Malformed model id: " .. engine.model)
    end
    if seen[engine.model] then
      table.insert(problems, "Duplicate model id: " .. engine.model)
    end
    seen[engine.model] = true
  end

  local lazy_plugins = require("lazy.core.config").plugins
  for _, name in ipairs({ "supermaven-nvim", "minuet-ai.nvim" }) do
    if not lazy_plugins[name] then
      table.insert(problems, "Plugin not installed: " .. name)
    end
  end
  if lazy_plugins["minuet-ai.nvim"] then
    load_plugin("minuet-ai.nvim")
    local config = require("minuet").config
    if not config.provider_options[config.provider] then
      table.insert(problems, "minuet provider '" .. tostring(config.provider) .. "' is not a known provider")
    end
  end
  if current == "supermaven" and not supermaven_running() then
    table.insert(problems, "Active engine is Supermaven but it is not running")
  end

  local key = M.anthropic_key()
  if not key then
    table.insert(problems, "No Anthropic API key found")
  end

  if #problems > 0 then
    return notify("Test found problems:\n- " .. table.concat(problems, "\n- "), vim.log.levels.ERROR)
  end
  notify("Local checks OK. Checking model names with the Anthropic API (" .. mask(key) .. ")…")

  check_models(claude_engines(), key, function(results)
    local bad = {}
    for _, engine in ipairs(claude_engines()) do
      local response = results[engine.model]
      if response.code == 401 then
        return notify("The API key " .. mask(key) .. " was rejected. " .. api_error(response), vim.log.levels.ERROR)
      end
      if response.code ~= 200 then
        table.insert(bad, engine.model .. ": " .. api_error(response))
      end
    end
    if #bad > 0 then
      notify("Unknown or unreachable models:\n- " .. table.concat(bad, "\n- "), vim.log.levels.ERROR)
      if target and results[target.model].code ~= 200 then
        return
      end
    else
      notify("All model names are valid: " .. table.concat(vim.tbl_keys(seen), ", "))
    end
    if target then
      ping(target, key)
    else
      notify("Active engine is " .. find_engine(current).label .. ", so no model was pinged. Try :autocomplete test haiku")
    end
  end)
end

local function status()
  local engine = find_engine(current)
  local lines = { "Engine: " .. engine.label }
  if engine.id == "supermaven" then
    table.insert(lines, "Supermaven running: " .. tostring(supermaven_running()))
  elseif engine.model then
    table.insert(lines, "Model: " .. engine.model)
  end
  local key = M.anthropic_key()
  table.insert(lines, "API key: " .. (key and (mask(key) .. " from " .. key_source()) or "not found"))
  table.insert(lines, "Log: " .. LOG_FILE)
  notify(table.concat(lines, "\n"))
end

local HELP_LINES = {
  ":autocomplete                      panel: engine, model, key, test, log, help",
  ":autocomplete key                  enter the API key in a hidden prompt",
  ":autocomplete supermaven           Supermaven (free)",
  ":autocomplete haiku|sonnet|opus|fable   Claude model, newest version",
  ":autocomplete claude opus 5.5      same, with family and version",
  ":autocomplete opus <key>           pick a model and save an API key",
  ":autocomplete model switch opus5.5  switch Claude model",
  ":autocomplete model switch         open the panel on the Model tab",
  ":autocomplete off                  no inline completion",
  ":autocomplete test [model]         check names, key and ping a model",
  ":autocomplete status               show the active engine",
  ":autocomplete log                  open the log",
  ":autocomplete help                 this list",
  "",
  "Model names are forgiving: opus, OPUS, opus5.5, opus 5.5, claude-opus-5-5",
  "Insert mode: <Tab> accept, <C-Right> accept word, <C-]> dismiss",
}

local function help()
  notify(table.concat(HELP_LINES, "\n"))
end

local function prompt_key(then_engine)
  vim.schedule(function()
    local ok, key = pcall(vim.fn.inputsecret, "Anthropic API key (hidden): ")
    key = ok and vim.trim(key or "") or ""
    if key == "" then
      return notify("No key entered, nothing changed", vim.log.levels.WARN)
    end
    if save_key(key) and then_engine then
      apply(then_engine)
    end
  end)
end

local function open_panel(tab)
  require("config.autocomplete_ui").open({
    engines = ENGINES,
    claude_engines = claude_engines,
    find_engine = find_engine,
    current = function()
      return current
    end,
    apply = function(id)
      if is_claude(id) and not M.anthropic_key() then
        return prompt_key(id)
      end
      apply(id)
    end,
    test = test,
    prompt_key = prompt_key,
    key = function()
      local key = M.anthropic_key()
      if key then
        return mask(key), key_source()
      end
    end,
    supermaven_running = supermaven_running,
    log_file = LOG_FILE,
    help_lines = HELP_LINES,
    subscribe = function(listener)
      listeners[listener] = true
      return function()
        listeners[listener] = nil
      end
    end,
  }, tab)
end

local function switch_model(words)
  local engine, used, err = resolve_model(words)
  if not engine then
    return notify(err, vim.log.levels.ERROR)
  end
  local key = words[used + 1]
  if key then
    vim.fn.histdel(":", -1)
    if not save_key(key) then
      return
    end
  end
  apply(engine.id)
end

local function run(args)
  local words = vim.deepcopy(args)
  local first = (words[1] or ""):lower()
  log("INFO", "command: " .. (first == "" and "(menu)" or first))

  if first == "" then
    return open_panel("home")
  end
  if first == "status" then
    return status()
  end
  if first == "key" then
    return prompt_key()
  end
  if first == "help" then
    return help()
  end
  if first == "log" then
    return vim.cmd("split " .. vim.fn.fnameescape(LOG_FILE))
  end
  if first == "test" then
    table.remove(words, 1)
    return test(words)
  end
  if first == "supermaven" then
    return apply("supermaven")
  end
  if OFF_WORDS[first] then
    return apply("off")
  end
  if first == "model" then
    table.remove(words, 1)
    local action = (words[1] or ""):lower()
    if action == "" then
      return status()
    end
    if action ~= "switch" then
      local hint = suggest(action, { "switch" })
      if not hint then
        return switch_model(words)
      end
      log("WARN", "read '" .. action .. "' as 'switch'")
    end
    table.remove(words, 1)
    if #words == 0 then
      return open_panel("model")
    end
    return switch_model(words)
  end

  local engine = resolve_model(words)
  if not engine then
    local hint = suggest(first, COMMANDS)
    if hint then
      return notify("Unknown option '" .. first .. "'. Did you mean " .. hint .. "?", vim.log.levels.ERROR)
    end
  end
  switch_model(words)
end

local function complete(_, line)
  local words = vim.split(vim.trim(line), "%s+")
  local typed = line:match("%s$") and "" or table.remove(words)
  local options = {}
  local second = words[2] and words[2]:lower()
  if #words == 1 then
    options = COMMANDS
  elseif #words == 2 and (second == "claude" or second == "test") then
    options = families()
  elseif #words == 2 and second == "model" then
    options = { "switch" }
  elseif #words == 3 and second == "model" then
    options = families()
  end
  return vim.tbl_filter(function(option)
    return vim.startswith(option, typed:lower())
  end, options)
end

local function accept()
  if current == "supermaven" and package.loaded["supermaven-nvim"] then
    local preview = require("supermaven-nvim.completion_preview")
    if preview.has_suggestion() then
      vim.schedule(preview.on_accept_suggestion)
      return ""
    end
  elseif is_claude(current) and package.loaded["minuet"] then
    local virtualtext = require("minuet.virtualtext").action
    if virtualtext.is_visible() then
      vim.schedule(virtualtext.accept)
      return ""
    end
  end
  return "<Tab>"
end

local function accept_word()
  if current == "supermaven" and package.loaded["supermaven-nvim"] then
    return require("supermaven-nvim.completion_preview").on_accept_suggestion_word()
  elseif is_claude(current) and package.loaded["minuet"] then
    return require("minuet.virtualtext").action.accept_word()
  end
end

local function dismiss()
  if current == "supermaven" and package.loaded["supermaven-nvim"] then
    return require("supermaven-nvim.completion_preview").on_dispose_inlay()
  elseif is_claude(current) and package.loaded["minuet"] then
    return require("minuet.virtualtext").action.dismiss()
  end
end

--- @name setup
--- @description Registers :Autocomplete (and the :autocomplete alias), the insert-mode keys and restores the last engine.
--- @example require("config.autocomplete").setup()
function M.setup()
  vim.api.nvim_create_user_command("Autocomplete", function(opts)
    local ok, err = pcall(run, opts.fargs)
    if not ok then
      notify("Command failed: " .. tostring(err), vim.log.levels.ERROR)
    end
  end, { nargs = "*", complete = complete, desc = "Switch inline completion engine" })

  vim.cmd(
    [[cnoreabbrev <expr> autocomplete getcmdtype() ==# ':' && getcmdline() ==# 'autocomplete' ? 'Autocomplete' : 'autocomplete']]
  )

  vim.keymap.set("i", "<Tab>", accept, { expr = true, silent = true, desc = "Accept inline completion" })
  vim.keymap.set("i", "<C-Right>", accept_word, { silent = true, desc = "Accept next word of completion" })
  vim.keymap.set("i", "<C-]>", dismiss, { silent = true, desc = "Dismiss inline completion" })

  vim.api.nvim_create_autocmd("BufEnter", {
    group = vim.api.nvim_create_augroup("AutocompleteEngine", { clear = true }),
    callback = function(event)
      if package.loaded["minuet"] then
        vim.b[event.buf].minuet_virtual_text_auto_trigger = is_claude(current)
      end
    end,
  })

  local saved = read_state() or "supermaven"
  if is_claude(saved) and not M.anthropic_key() then
    log("WARN", "saved engine " .. saved .. " needs an API key, falling back to supermaven")
    saved = "supermaven"
  end
  current = saved
  vim.api.nvim_create_autocmd("InsertEnter", {
    once = true,
    callback = function()
      apply(saved, true)
    end,
  })
end

return M
