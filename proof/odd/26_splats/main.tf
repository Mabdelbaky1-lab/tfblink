resource "aws_instance" "a" {
  count         = 2
  ami           = "ami-1"
  instance_type = "t3.micro"
}
resource "aws_instance" "b" {
  ami           = "ami-1"
  instance_type = "t3.micro"
}
output "a" { value = aws_instance.a[*].root_block_device[0].volume_id }
output "b" { value = aws_instance.a.*.root_block_device.0.volume_id }
output "c" { value = aws_instance.b[*].id }
output "d" { value = aws_instance.b.*.id }
output "e" { value = aws_instance.a[*].ebs_block_device[*].volume_id }
output "f" { value = aws_instance.a[*].tags["Name"] }
output "g" { value = aws_instance.a[*].tags.Name }
output "h" { value = (aws_instance.a)[0].id }
output "i" { value = [for i in aws_instance.a : i.root_block_device[*].volume_id] }
