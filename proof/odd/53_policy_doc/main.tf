variable "st" { default = [{ a = ["x"], c = { test = "StringEquals" } }] }
data "aws_iam_policy_document" "p" {
  dynamic "statement" {
    for_each = var.st
    content {
      actions   = statement.value.a
      effect    = lookup(statement.value, "effect", "Allow")
      resources = [for r in ["a"] : "${r}/*"]
      dynamic "condition" {
        for_each = [statement.value.c]
        iterator = c
        content {
          test     = c.value.test
          variable = "x"
          values   = [statement.key]
        }
      }
    }
  }
}
