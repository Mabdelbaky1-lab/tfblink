resource "aws_iam_role" "tiles" {
  name               = "${var.name}-tiles"
  assume_role_policy = data.aws_iam_policy_document.assume.json
}

resource "aws_iam_instance_profile" "tiles" {
  name = "${var.name}-tiles"
  role = aws_iam_role.tiles.name
}

data "aws_iam_policy_document" "assume" {
  statement {
    actions = ["sts:AssumeRole"]

    principals {
      type        = "Service"
      identifiers = ["ec2.amazonaws.com"]
    }
  }
}
