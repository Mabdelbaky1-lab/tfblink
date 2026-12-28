resource "aws_vpc" "a" {
  cidr_block = "${~ var.x ~}"
}
variable "x" {}
output "p" { value = "C:\\dir\\" }
output "q" { value = "a%b $ { % { 100%" }
output "r" { value = "$$${var.x}" }
