locals {
  a = max(
    1,
    2
  )
  b = (1 + 2)
  c = { "a.b" = 1, "c d" : 2 }
  d = local.c["a.b"]
  e = local.c["c d"]
  f = !(true && false) || -local.a > 0
  g = "a${1}b${"c"}${local.c["a.b"]}"
  h = [for k, v in local.c : "${k}=${v}" if !startswith(k, "x")]
}
resource "aws_vpc" "v" {
  cidr_block = "10.0.0.0/16"
  tags       = { g = local.g }
}
