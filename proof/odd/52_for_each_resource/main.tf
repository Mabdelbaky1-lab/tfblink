resource "aws_vpc" "v" {
  for_each   = toset(["10.0.0.0/16"])
  cidr_block = each.value
}
resource "aws_subnet" "s" {
  for_each   = aws_vpc.v
  vpc_id     = each.value.id
  cidr_block = cidrsubnet(each.value.cidr_block, 8, 0)
}
data "aws_subnet" "d" {
  for_each = { for k, s in aws_subnet.s : k => s.id }
  id       = each.value
}
output "a" { value = [for s in data.aws_subnet.d : s.cidr_block] }
output "b" { value = values(aws_subnet.s)[*].arn }
output "c" { value = values(aws_subnet.s).*.id[0] }
output "d" { value = aws_subnet.s["10.0.0.0/16"].tags["x"] }
output "e" { value = keys(aws_vpc.v)[0] }
output "f" { value = element([for s in aws_subnet.s : s.id], 0) }
