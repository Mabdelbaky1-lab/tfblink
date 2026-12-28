variable "l" {
  type    = "list"
  default = []
}
resource "aws_vpc" "a" {
  count      = "${length(var.l)}"
  cidr_block = "${element(var.l, count.index)}"
  tags       = "${map("a", "b")}"
}
output "x" { value = "${aws_vpc.a.*.id}" }
output "y" { value = ["${aws_vpc.a.*.id}"] }
