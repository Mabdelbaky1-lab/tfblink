resource "aws_vpc" "a" {
  cidr_block = provider::aws::trim_iam_role_path("arn:aws:iam::1:role/a/b") == "" ? "10.0.0.0/16" : "10.1.0.0/16"
}
output "a" { value = provider::aws::arn_parse("arn:aws:iam::444455556666:role/x").account_id }
output "b" { value = core::upper("a") }
output "c" { value = provider::terraform::encode_expr([1]) }
output "d" { value = max([1, 2]...) }
output "e" { value = templatestring("$${a}", { a = 1 }) }
