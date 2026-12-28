variable "a" { type = bool }
variable "b" { type = bool }
resource "aws_vpc" "a" {
  count = (
    var.a
    && !var.b
    || (
      var.b
    )
    ? 1
    : 0
  )
  cidr_block = join(".", [
    "10",
    var.a ? "0" : "1", "0",
    "0/16",
  ])
  tags = {
    x = var.a ? "1" : var.b ? "2" : "3"
    y = -1 - -1
    z = "a" == "b" ? null : "c"
  }
}
