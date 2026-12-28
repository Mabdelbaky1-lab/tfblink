# <img src="sign/sign.svg" width="34" align="top" alt=""> tfblink

**Which lines of your Terraform break when you update the AWS provider?** See them before you update, with what to write instead. No Terraform, no plug-in, no internet needed. [اقرأ بالعربية](README.ar.md)

> **Not released yet.** The lists inside are a trial: 6 versions, and the full content of only a part of the types. What is missing is named and never called fine.

In your project:

```
tfblink upgrade 6
```

Or drop your folder on the page. It is read in your browser, nothing is uploaded.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="github/result-en-dark.png">
  <img src="github/result-en-light.png" alt="An invented project on its way from version 5.100.0 to 6.75.0. Each line is a file. Four places break: vpc is now domain in network/nat.tf, log_group_name is gone in network/logs.tf, and two in tiles/server.tf.">
</picture>

Each line is one file on its way to the new version. A line that hangs down breaks.

## What you get

| | |
|---|---|
| **Breaks** | the new version stops with an error here |
| **Version rule** | the rule in your code does not allow the new version |
| **Old** | still works, but is called deprecated |
| **Look here yourself** | the meaning changed, not the name. No list can decide this |
| **Not checked** | what was left out, and why. The tool does not guess |

- **A patch** for the changes that a machine can write: `tfblink patch 6` shows those that already work today, `--with-update` adds those that work only with the new version, `--write` changes the files
- **Any two versions** in the lists, also small steps: `tfblink upgrade 6.75.0 --from 6.20.0`
- **Wrong names** in the version you use now, with "did you mean": `tfblink check`
- **How far you can go** without a change: `tfblink range`
- **The life of one resource**: `tfblink history aws_instance`
- **For other programs**: `--format json`, `github` (marks beside the lines), `markdown` (a report) or `sarif`
- **In front of an AI agent**: `tfblink check --strict --format json` tells it which names it invented

## Build it

Rust and Node, nothing else. Nothing is downloaded.

```
./build.sh      # dist/tfblink, and dist/tfblink-offline.html: the page as one file that opens with a double click
./check.sh      # all checks
```

The page for others needs Rust's part for the web once: `rustup target add wasm32-unknown-unknown`. How the engine works: [core/ENGINE.md](core/ENGINE.md).

## What it cannot know

A list knows names, not meanings. New defaults and new rules for values are not in any list. The known ones from the official guides stand under "Look here yourself". Modules that are loaded from elsewhere, and providers other than AWS, stand under "Not checked".

It does not replace `terraform validate` or `tofu validate`. It answers before you have downloaded anything.

## Where the lists come from

From [terraform-aws-schema](https://github.com/lonegunmanb/terraform-aws-schema) (MIT), made out of the [AWS provider](https://github.com/hashicorp/terraform-provider-aws) (MPL-2.0). The hints come from the upgrade guides of the provider.

MIT licence. Not made or approved by HashiCorp, OpenTofu or Amazon. AI tools helped in the process.
