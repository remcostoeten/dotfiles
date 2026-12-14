return {
  {
    "supermaven-inc/supermaven-nvim",
    lazy = true,
    cmd = {
      "SupermavenUseFree",
      "SupermavenUsePro",
      "SupermavenStart",
      "SupermavenStop",
      "SupermavenStatus",
    },
    opts = {
      ignore_filetypes = {
        TelescopePrompt = true,
        snacks_picker_input = true,
      },
      color = {
        suggestion_color = "#808080",
        cterm = 244,
      },
      disable_inline_completion = false,
      disable_keymaps = true,
    },
  },

  {
    "milanglacier/minuet-ai.nvim",
    lazy = true,
    dependencies = { "nvim-lua/plenary.nvim" },
    init = function()
      require("config.autocomplete").setup()
    end,
    opts = function()
      return {
        provider = "claude",
        n_completions = 1,
        context_window = 8000,
        provider_options = {
          claude = {
            model = "claude-haiku-5-5",
            max_tokens = 256,
            api_key = require("config.autocomplete").anthropic_key,
          },
        },
        virtualtext = {
          auto_trigger_ft = {},
          keymap = {},
        },
      }
    end,
  },

  {
    "saghen/blink.cmp",
    opts = {
      keymap = {
        preset = "enter",
        ["<Tab>"] = { "fallback" },
        ["<S-Tab>"] = { "fallback" },
      },
    },
  },
}
