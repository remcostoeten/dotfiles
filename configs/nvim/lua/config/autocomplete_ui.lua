local M = {}

local TABS = {
  { id = "home", name = "Home", key = "H" },
  { id = "engine", name = "Engine", key = "E" },
  { id = "model", name = "Model", key = "M" },
  { id = "key", name = "Key", key = "K" },
  { id = "test", name = "Test", key = "T" },
  { id = "log", name = "Log", key = "L" },
  { id = "help", name = "Help", key = "?" },
}

local LINKS = {
  AutocompleteH1 = "LazyH1",
  AutocompleteH2 = "LazyH2",
  AutocompleteButton = "LazyButton",
  AutocompleteButtonActive = "LazyButtonActive",
  AutocompleteSpecial = "LazySpecial",
  AutocompleteComment = "LazyComment",
  AutocompleteProp = "LazyProp",
  AutocompleteActive = "LazyReasonPlugin",
  AutocompleteValue = "LazyReasonEvent",
}

local LEVEL_HL = {
  [vim.log.levels.ERROR] = "DiagnosticError",
  [vim.log.levels.WARN] = "DiagnosticWarn",
  [vim.log.levels.INFO] = "DiagnosticInfo",
}

local ns = vim.api.nvim_create_namespace("autocomplete_ui")

local state = {
  tab = "home",
  messages = {},
  actions = {},
}

local function is_open()
  return state.win and vim.api.nvim_win_is_valid(state.win)
end

local function new_canvas(width)
  local canvas = { lines = { "" }, marks = {}, width = width }

  function canvas.append(text, hl)
    local row = #canvas.lines
    local start = #canvas.lines[row]
    canvas.lines[row] = canvas.lines[row] .. text
    if hl then
      table.insert(canvas.marks, { row - 1, start, start + #text, hl })
    end
    return canvas
  end

  function canvas.nl()
    table.insert(canvas.lines, "")
    return canvas
  end

  function canvas.col()
    return vim.fn.strdisplaywidth(canvas.lines[#canvas.lines])
  end

  function canvas.row()
    return #canvas.lines
  end

  return canvas
end

local function render_tabs(canvas)
  canvas.nl().append("  ")
  for index, tab in ipairs(TABS) do
    local label = " " .. tab.name .. " (" .. tab.key .. ") "
    if canvas.col() + vim.fn.strdisplaywidth(label) > canvas.width - 2 then
      canvas.nl().append("  ")
    end
    local active = tab.id == state.tab
    local hl = active and (tab.id == "home" and "AutocompleteH1" or "AutocompleteButtonActive") or "AutocompleteButton"
    local start = #canvas.lines[#canvas.lines]
    canvas.append(label, hl)
    local paren = label:find("%(")
    if not (active and tab.id == "home") then
      table.insert(canvas.marks, { #canvas.lines - 1, start + paren - 1, start + paren + #tab.key, "AutocompleteSpecial" })
    end
    if index < #TABS then
      canvas.append(" ")
    end
  end
  canvas.nl().nl()
end

local function heading(canvas, text, count)
  canvas.append("  ").append(text, "AutocompleteH2")
  if count then
    canvas.append(" (" .. count .. ")", "AutocompleteComment")
  end
  canvas.nl()
end

local function prop(canvas, label, value, hl)
  canvas.append("  ").append(string.format("%-12s", label), "AutocompleteProp").append(value, hl or "AutocompleteValue").nl()
end

local function action_line(canvas, action, parts)
  state.actions[canvas.row()] = action
  canvas.append("    ")
  for _, part in ipairs(parts) do
    canvas.append(part[1], part[2])
  end
  canvas.nl()
end

local function hint(canvas, text)
  canvas.nl().append("  " .. text, "AutocompleteComment").nl()
end

local function render_messages(canvas, limit)
  local messages = state.messages
  heading(canvas, "Recent", #messages)
  if #messages == 0 then
    canvas.append("    nothing yet", "AutocompleteComment").nl()
    return
  end
  for index = #messages, math.max(1, #messages - limit + 1), -1 do
    local message = messages[index]
    local first = true
    for _, text in ipairs(vim.split(message.text, "\n")) do
      canvas.append("    ")
      if first then
        canvas.append(message.time .. "  ", "AutocompleteComment").append("● ", LEVEL_HL[message.level] or "DiagnosticInfo")
      else
        canvas.append("            ")
      end
      canvas.append(text, message.level >= vim.log.levels.WARN and LEVEL_HL[message.level] or nil).nl()
      first = false
    end
  end
end

local function engine_parts(ctx, engine)
  local active = engine.id == ctx.current()
  return {
    { active and "● " or "○ ", active and "AutocompleteActive" or "AutocompleteComment" },
    { string.format("%-20s", engine.label), active and "AutocompleteActive" or nil },
    { engine.model or engine.detail, "AutocompleteComment" },
  }
end

local VIEWS = {}

function VIEWS.home(canvas, ctx)
  local engine = ctx.find_engine(ctx.current())
  local masked, source = ctx.key()
  heading(canvas, "Status")
  prop(canvas, "Engine", engine.label, "AutocompleteActive")
  prop(canvas, "Model", engine.model or "none", engine.model and nil or "AutocompleteComment")
  prop(canvas, "API key", masked and (masked .. "  from " .. source) or "not set", masked and nil or "DiagnosticWarn")
  prop(canvas, "Supermaven", ctx.supermaven_running() and "running" or "stopped", "AutocompleteComment")
  prop(canvas, "Log", vim.fn.fnamemodify(ctx.log_file, ":~"), "AutocompleteComment")
  canvas.nl()
  render_messages(canvas, 8)
  hint(canvas, "E engine  M model  K key  T test  L log  ? help  q close")
end

function VIEWS.engine(canvas, ctx)
  heading(canvas, "Engines", #ctx.engines)
  for _, engine in ipairs(ctx.engines) do
    action_line(canvas, function()
      ctx.apply(engine.id)
    end, engine_parts(ctx, engine))
  end
  hint(canvas, "<CR> switch  j/k move")
end

function VIEWS.model(canvas, ctx)
  local models = ctx.claude_engines()
  heading(canvas, "Claude models", #models)
  for _, engine in ipairs(models) do
    action_line(canvas, function()
      ctx.apply(engine.id)
    end, engine_parts(ctx, engine))
  end
  hint(canvas, "<CR> switch to this model (asks for a key if none is set)")
end

function VIEWS.key(canvas, ctx)
  local masked, source = ctx.key()
  heading(canvas, "Anthropic API key")
  prop(canvas, "Key", masked or "not set", masked and nil or "DiagnosticWarn")
  prop(canvas, "Source", source or "none", "AutocompleteComment")
  canvas.nl()
  action_line(canvas, function()
    ctx.prompt_key()
  end, { { "󰌋 ", "AutocompleteSpecial" }, { masked and "Replace key" or "Add key" } })
  action_line(canvas, function()
    ctx.test({})
  end, { { "󰙨 ", "AutocompleteSpecial" }, { "Test key and active model" } })
  hint(canvas, "Typed in a hidden prompt and stored as secret anthropic-api-key. Manage it in a shell with: secret")
end

function VIEWS.test(canvas, ctx)
  heading(canvas, "Run a test")
  action_line(canvas, function()
    ctx.test({})
  end, { { "󰙨 ", "AutocompleteSpecial" }, { string.format("%-20s", "Active engine") }, { "local checks, ping if Claude", "AutocompleteComment" } })
  for _, engine in ipairs(ctx.claude_engines()) do
    action_line(canvas, function()
      ctx.test({ engine.id })
    end, { { "󰙨 ", "AutocompleteSpecial" }, { string.format("%-20s", engine.label) }, { engine.model, "AutocompleteComment" } })
  end
  canvas.nl()
  render_messages(canvas, 12)
  hint(canvas, "<CR> run  checks names and key, then pings the model with one tiny request")
end

function VIEWS.log(canvas, ctx)
  local lines = vim.fn.filereadable(ctx.log_file) == 1 and vim.fn.readfile(ctx.log_file) or {}
  local shown = math.min(#lines, 40)
  heading(canvas, "Log", #lines)
  for index = #lines - shown + 1, #lines do
    local line = lines[index]
    local stamp, level, rest = line:match("^(%S+ %S+) %[(%u+)%] (.*)$")
    if stamp then
      local hl = level == "ERROR" and "DiagnosticError" or level == "WARN" and "DiagnosticWarn" or nil
      canvas.append("    ").append(stamp:sub(12) .. "  ", "AutocompleteComment").append(rest, hl).nl()
    else
      canvas.append("    " .. line).nl()
    end
  end
  hint(canvas, "o open the full log  R refresh")
end

function VIEWS.help(canvas, ctx)
  heading(canvas, "Commands")
  for _, line in ipairs(ctx.help_lines) do
    local command, description = line:match("^(:%S+[^%s]*.-)%s%s+(.*)$")
    if command then
      canvas.append("    ").append(string.format("%-42s", command), "AutocompleteSpecial").append(description, "AutocompleteComment").nl()
    elseif line ~= "" then
      canvas.append("    " .. line, "AutocompleteComment").nl()
    end
  end
  canvas.nl()
  heading(canvas, "Panel keys")
  for _, pair in ipairs({
    { "H E M K T L ?", "switch tab" },
    { "<Tab> / <S-Tab>", "next / previous tab" },
    { "<CR>", "run the item under the cursor" },
    { "R", "refresh" },
    { "q / <Esc>", "close" },
  }) do
    canvas.append("    ").append(string.format("%-42s", pair[1]), "AutocompleteSpecial").append(pair[2], "AutocompleteComment").nl()
  end
end

local function first_action_row()
  local rows = vim.tbl_keys(state.actions)
  table.sort(rows)
  return rows[1]
end

local function render(reset_cursor)
  if not is_open() then
    return
  end
  local width = vim.api.nvim_win_get_width(state.win)
  local canvas = new_canvas(width)
  state.actions = {}
  render_tabs(canvas)
  VIEWS[state.tab](canvas, state.ctx)

  vim.bo[state.buf].modifiable = true
  vim.api.nvim_buf_set_lines(state.buf, 0, -1, false, canvas.lines)
  vim.bo[state.buf].modifiable = false
  vim.api.nvim_buf_clear_namespace(state.buf, ns, 0, -1)
  for _, mark in ipairs(canvas.marks) do
    vim.api.nvim_buf_set_extmark(state.buf, ns, mark[1], mark[2], { end_col = mark[3], hl_group = mark[4] })
  end

  local row = vim.api.nvim_win_get_cursor(state.win)[1]
  if reset_cursor or row > #canvas.lines then
    row = first_action_row() or 1
  end
  vim.api.nvim_win_set_cursor(state.win, { row, 0 })
end

local function set_tab(id)
  state.tab = id
  render(true)
end

local function cycle(step)
  for index, tab in ipairs(TABS) do
    if tab.id == state.tab then
      return set_tab(TABS[(index - 1 + step) % #TABS + 1].id)
    end
  end
end

local function close()
  if state.unsubscribe then
    state.unsubscribe()
    state.unsubscribe = nil
  end
  if is_open() then
    vim.api.nvim_win_close(state.win, true)
  end
  state.win = nil
end

local function run_action()
  local row = vim.api.nvim_win_get_cursor(state.win)[1]
  local action = state.actions[row]
  if action then
    action()
    vim.schedule(function()
      render(false)
    end)
  end
end

local function create_window()
  for group, target in pairs(LINKS) do
    vim.api.nvim_set_hl(0, group, { link = target, default = true })
  end

  state.buf = vim.api.nvim_create_buf(false, true)
  vim.bo[state.buf].bufhidden = "wipe"
  vim.bo[state.buf].filetype = "autocomplete"

  local columns, rows = vim.o.columns, vim.o.lines
  local width = math.min(110, math.floor(columns * 0.8))
  local height = math.min(36, math.floor(rows * 0.75))
  state.win = vim.api.nvim_open_win(state.buf, true, {
    relative = "editor",
    width = width,
    height = height,
    row = math.floor((rows - height) / 2) - 1,
    col = math.floor((columns - width) / 2),
    style = "minimal",
    border = "rounded",
    title = " Autocomplete ",
    title_pos = "center",
  })
  vim.wo[state.win].cursorline = true
  vim.wo[state.win].wrap = false
  vim.wo[state.win].winhighlight = "Normal:NormalFloat,FloatBorder:FloatBorder,CursorLine:Visual"

  local function map(lhs, fn)
    vim.keymap.set("n", lhs, fn, { buffer = state.buf, nowait = true, silent = true })
  end
  for _, tab in ipairs(TABS) do
    map(tab.key, function()
      set_tab(tab.id)
    end)
  end
  map("<Tab>", function()
    cycle(1)
  end)
  map("<S-Tab>", function()
    cycle(-1)
  end)
  map("<CR>", run_action)
  map("R", function()
    render(false)
  end)
  map("o", function()
    local file = state.ctx.log_file
    close()
    vim.cmd("split " .. vim.fn.fnameescape(file))
  end)
  map("q", close)
  map("<Esc>", close)

  vim.api.nvim_create_autocmd({ "WinLeave", "BufWipeout" }, {
    buffer = state.buf,
    once = true,
    callback = function()
      vim.schedule(close)
    end,
  })
  vim.api.nvim_create_autocmd("VimResized", {
    buffer = state.buf,
    callback = function()
      render(false)
    end,
  })
end

--- @name open
--- @description Opens the Lazy-style autocomplete panel on the given tab, reusing it when it is already open.
--- @example require("config.autocomplete_ui").open(ctx, "model")
function M.open(ctx, tab)
  state.ctx = ctx
  state.tab = tab or "home"
  if not is_open() then
    create_window()
    state.unsubscribe = ctx.subscribe(function(text, level)
      table.insert(state.messages, { text = text, level = level, time = os.date("%H:%M:%S") })
      if #state.messages > 50 then
        table.remove(state.messages, 1)
      end
      vim.schedule(function()
        render(false)
      end)
    end)
  end
  render(true)
end

return M
