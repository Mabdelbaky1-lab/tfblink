resource "aws_cloudwatch_log_group" "flow" {
  name              = "/harbour/${var.name}/flow"
  retention_in_days = 30
}

resource "aws_flow_log" "harbour" {
  vpc_id         = aws_vpc.harbour.id
  traffic_type   = "REJECT"
  iam_role_arn   = aws_iam_role.flow.arn
  log_group_name = aws_cloudwatch_log_group.flow.name
}

resource "aws_iam_role" "flow" {
  name               = "${var.name}-flow"
  assume_role_policy = data.aws_iam_policy_document.flow.json
}

data "aws_iam_policy_document" "flow" {
  statement {
    actions = ["sts:AssumeRole"]

    principals {
      type        = "Service"
      identifiers = ["vpc-flow-logs.amazonaws.com"]
    }
  }
}
