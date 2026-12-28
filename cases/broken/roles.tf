resource "aws_iam_role" "gate" {
  name = "gate"

resource "aws_eip" "two" {
  vpc = true
}
