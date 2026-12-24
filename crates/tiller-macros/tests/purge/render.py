import ast
import configparser
import json
import sys

import jinja2


class Refused(Exception):
    pass


class Status:
    def __init__(self, objects):
        self.objects = objects

    def __getitem__(self, name):
        return self.objects[str(name).strip()]

    def __contains__(self, name):
        return str(name).strip() in self.objects


def refuse(message):
    raise Refused(message)


def render(templates, defaults, case):
    messages = []
    called = []
    keeper = case["keeper"]
    variables = {**defaults[keeper], **case["variables"]}
    status = {**case["status"], "gcode_macro " + keeper: variables}
    context = dict(variables) if case["macro"] == keeper else {}
    context["printer"] = Status(status)
    context["rawparams"] = case["rawparams"]
    context["params"] = case["params"]
    context["action_respond_info"] = lambda message: messages.append(message) or ""
    context["action_raise_error"] = refuse
    context["action_call_remote_method"] = (
        lambda method, **arguments: called.append([method, arguments]) or ""
    )

    try:
        text, refusal = templates[case["macro"]].render(context), None
    except Refused as refused:
        text, refusal = "", str(refused)

    gcode = [line.strip() for line in text.split("\n") if line.strip()]
    return {"gcode": gcode, "messages": messages, "refusal": refusal, "called": called}


request = json.load(sys.stdin)
config = configparser.RawConfigParser(strict=False, inline_comment_prefixes=(";", "#"))
config.read_string(request["config"])
defaults = {
    name.split()[1]: {
        option[len("variable_"):]: ast.literal_eval(value)
        for option, value in config[name].items()
        if option.startswith("variable_")
    }
    for name in config.sections()
}
environment = jinja2.Environment("{%", "%}", "{", "}")
templates = {
    name.split()[1]: environment.from_string(config[name]["gcode"])
    for name in config.sections()
}

json.dump([render(templates, defaults, case) for case in request["cases"]], sys.stdout)
