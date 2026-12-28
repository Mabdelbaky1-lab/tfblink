module "m" {
  source = "./m"
  cfg    = { name = "x", more = { deep = 1 } }
  list   = "${["a"]}"
  tags   = null
  any    = [1, { a = 2 }]
  sg     = aws_vpc.v
}
resource "aws_vpc" "v" { cidr_block = "10.0.0.0/16" }
