variable "b" {
  type    = bool
  default = "1"
}
variable "n" {
  type    = number
  default = "1e3"
}
variable "n2" {
  type    = number
  default = "+5"
}
variable "n3" {
  type    = number
  default = ".5"
}
variable "t" {
  type    = string
  default = 5
}
variable "l" {
  type    = set(string)
  default = [1, true, "a"]
}
resource "aws_instance" "a" {
  ami           = "ami-1"
  instance_type = "t3.micro"
  ebs_optimized = "0"
  monitoring    = "true"
}
