variable "name" {
  type = string
}

variable "domain" {
  type = string
}

variable "vpc_id" {
  type = string
}

variable "subnet_ids" {
  type = list(string)
}

variable "target_id" {
  type = string
}

resource "aws_lb" "web" {
  name               = var.name
  load_balancer_type = "application"
  subnets            = var.subnet_ids
}

resource "aws_lb_target_group" "tiles" {
  name     = "${var.name}-tiles"
  port     = 8080
  protocol = "HTTP"
  vpc_id   = var.vpc_id

  health_check {
    path = "/healthy"
  }
}

resource "aws_lb_target_group_attachment" "tiles" {
  target_group_arn = aws_lb_target_group.tiles.arn
  target_id        = var.target_id
}

resource "aws_lb_listener" "https" {
  load_balancer_arn = aws_lb.web.arn
  port              = 443
  protocol          = "HTTPS"
  certificate_arn   = aws_acm_certificate_validation.web.certificate_arn

  default_action {
    type             = "forward"
    target_group_arn = aws_lb_target_group.tiles.arn
  }
}
