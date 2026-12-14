local map = LazyVim.safe_keymap_set

map("n", "<leader>wq", "<cmd>wqa<cr>", { desc = "Write & quit all" })
map("n", "<leader>qq", "<cmd>qa<cr>", { desc = "Quit all" })
map("n", "<leader>ww", "<cmd>wa<cr>", { desc = "Write all" })
map("n", "<leader>wj", "<cmd>lnext<cr>", { desc = "Next location" })
map("n", "<leader>wk", "<cmd>lprev<cr>", { desc = "Previous location" })
map("n", "<C-h>", "<cmd>wincmd h<cr>", { desc = "Go to left window" })
map("n", "<C-j>", "<cmd>wincmd j<cr>", { desc = "Go to lower window" })
map("n", "<C-k>", "<cmd>wincmd k<cr>", { desc = "Go to upper window" })
map("n", "<C-l>", "<cmd>wincmd l<cr>", { desc = "Go to right window" })
map("n", "<C-S-h>", "<cmd>split<cr>", { desc = "Horizontal split" })
map("n", "<C-S-l>", "<cmd>vsplit<cr>", { desc = "Vertical split" })
map("n", "<C-S-;>", "<C-w>w", { desc = "Cycle clockwise through windows" })
map("i", "jj", "<Esc>", { desc = "Exit insert mode" })

-- Tab to cycle buffers
map("n", "<Tab>", "<cmd>bn<cr>", { desc = "Next buffer" })
map("n", "<S-Tab>", "<cmd>bp<cr>", { desc = "Prev buffer" })

-- Ctrl-A to select all
map("n", "<C-a>", "ggVG", { desc = "Select all" })
map("i", "<C-a>", "<Esc>ggVG", { desc = "Select all" })

-- Delete without yanking (black hole register)
vim.keymap.set("v", "x", '"_x', { desc = "Delete without yanking", silent = true })
vim.keymap.set("v", "X", '"_X', { desc = "Delete without yanking (backward)", silent = true })

-- Ctrl-C to copy selection to system clipboard
map("v", "<C-c>", '"+y', { desc = "Copy to clipboard" })

-- Ctrl-X to clear file without overwriting clipboard
map("n", "<C-x>", "gg\"_dG", { desc = "Clear file (no clipboard)" })

map("n", "<leader>ac", function()
  Snacks.terminal({ "claude" }, { win = { position = "right", width = 0.45 } })
end, { desc = "Claude Code" })
map("n", "<leader>ao", function()
  Snacks.terminal({ "codex" }, { win = { position = "right", width = 0.45 } })
end, { desc = "Codex" })

-- Ctrl-Shift-Up/Down to extend selection line-wise
map("n", "<C-S-Up>", "V<Up>", { desc = "Extend selection up" })
map("n", "<C-S-Down>", "V<Down>", { desc = "Extend selection down" })
map("v", "<C-S-Up>", "<Up>", { desc = "Extend selection up" })
map("v", "<C-S-Down>", "<Down>", { desc = "Extend selection down" })

-- Theme picker
map("n", "<leader>uC", function()
  LazyVim.pick("colorscheme")
end, { desc = "Pick colorscheme" })
map("n", "<leader>uF", function()
  require("config.ghostty_presets").pick()
end, { desc = "Ghostty typography preset" })

local fast_scroll = { pending = 0, key = "j", timer = nil }

local function fast_scroll_step()
  if fast_scroll.pending <= 0 then
    fast_scroll.timer:stop()
    return
  end
  fast_scroll.pending = fast_scroll.pending - 1
  vim.api.nvim_feedkeys(fast_scroll.key, "n", false)
end

local function fast_scroll_start(key)
  if fast_scroll.key ~= key then
    fast_scroll.pending = 0
    fast_scroll.key = key
  end
  fast_scroll.pending = math.min(fast_scroll.pending + 4 * vim.v.count1, 24)
  fast_scroll.timer = fast_scroll.timer or vim.uv.new_timer()
  if not fast_scroll.timer:is_active() then
    fast_scroll.timer:start(0, 6, vim.schedule_wrap(fast_scroll_step))
  end
end

map({ "n", "x" }, "<A-j>", function()
  fast_scroll_start("j")
end, { desc = "Fast scroll down (4 lines, line by line)" })
map({ "n", "x" }, "<A-k>", function()
  fast_scroll_start("k")
end, { desc = "Fast scroll up (4 lines, line by line)" })
