resource "aws_instance" "a" {
  count         = 2
  ami           = "x"
  instance_type = "y"
}
output "a" { value = aws_instance.a.*.root_block_device.0.volume_id }
output "b" { value = element(concat(aws_instance.a.*.root_block_device.0.volume_id, [""]), 0) }
output "c" { value = aws_instance.a[*].root_block_device.0.volume_id }
