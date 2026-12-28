locals {
  xs = [{ az = "a", n = 1 }, { az = "a", n = 2 }]
  g  = { for x in local.xs : x.az => x.n... }
  h  = { for i, x in local.xs : "${x.az}${i}" => x if x.n > 1 && !contains([3], x.n) }
}
resource "aws_vpc" "a" {
  for_each   = local.g
  cidr_block = "10.${each.value[0]}.0.0/16"
}
output "h" { value = local.h["a1"].n }
