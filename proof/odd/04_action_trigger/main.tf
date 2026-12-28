resource "aws_instance" "a" {
  ami           = "ami-12345678"
  instance_type = "t3.micro"
  lifecycle {
    action_trigger {
      events  = [after_create, before_update]
      actions = [action.aws_ec2_stop_instance.stop]
    }
  }
}
action "aws_ec2_stop_instance" "stop" {
  config {
    instance_id = aws_instance.a.id
  }
}
