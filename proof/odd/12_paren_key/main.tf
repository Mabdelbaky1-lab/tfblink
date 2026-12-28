variable "tags" { type = map(string) }
resource "aws_vpc" "a" {
  for_each   = var.tags
  cidr_block = "10.0.0.0/16"
  tags       = merge([for k, v in var.tags : { (k) = v }]...)
}
variable "opts" { type = map(string) }
resource "aws_instance" "a" {
  ami           = "ami-1"
  instance_type = "t3.micro"
  tags          = { for k, v in { (var.opts.a) = 1 } : (k) => tostring(v) }
}
module "m" {
  source = "./m"
  list   = [for name in ["a"] : { (name) = "x" }]
}
