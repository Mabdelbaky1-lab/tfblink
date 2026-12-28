variable "acts" {
  type = list(object({ type = string, fwd = optional(list(object({ arn = string, w = optional(number) })), []) }))
}
resource "aws_lb_listener" "l" {
  load_balancer_arn = "arn:aws:elasticloadbalancing:eu-central-1:444455556666:loadbalancer/app/x/50dc6c495c0c9188"
  port              = "80"
  dynamic "default_action" {
    for_each = var.acts
    iterator = act
    content {
      type = act.value.type
      dynamic "forward" {
        for_each = length(act.value.fwd) > 0 ? [act.value.fwd] : []
        content {
          dynamic "target_group" {
            for_each = forward.value
            content {
              arn    = target_group.value.arn
              weight = target_group.value.w
            }
          }
        }
      }
    }
  }
}
