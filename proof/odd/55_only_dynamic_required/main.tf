resource "aws_lb_listener" "l" {
  load_balancer_arn = "arn:aws:elasticloadbalancing:eu-central-1:444455556666:loadbalancer/app/x/50dc6c495c0c9188"
  dynamic "default_action" {
    for_each = [1]
    content { type = "forward" }
  }
}
resource "aws_autoscaling_group" "a" {
  max_size = 1
  min_size = "0"
  mixed_instances_policy {
    launch_template {
      dynamic "launch_template_specification" {
        for_each = [1]
        content { launch_template_id = "x" }
      }
    }
  }
  dynamic "tag" {
    for_each = data.aws_default_tags.d.tags
    content {
      key                 = tag.key
      value               = tag.value
      propagate_at_launch = true
    }
  }
}
data "aws_default_tags" "d" {}
