#!/usr/bin/env python3
import hashlib
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SCHEMA_DIR = ROOT / "schemas"
SYNTHETIC_DIR = ROOT / "tests" / "synthetic"
BASE_DIR = SYNTHETIC_DIR / "base"
CASES_PATH = SYNTHETIC_DIR / "cases.json"

CONTRACTS = (
    "site.v1",
    "sensor.v1",
    "audio-frame.v1",
    "clock-state.v1",
    "calibration.v1",
    "observation.v1",
    "classification.v1",
    "localization.v1",
    "acoustic-event.v1",
    "environment.v1",
    "alert.v1",
    "verification.v1",
)
EXPECTATIONS = frozenset({"valid", "schema", "semantic"})
SUPPORTED_KEYWORDS = frozenset(
    {
        "$schema", "$defs", "$ref", "type", "const", "enum", "minimum", "maximum",
        "exclusiveMinimum", "exclusiveMaximum", "minLength", "maxLength", "pattern",
        "required", "properties", "additionalProperties", "items", "minItems",
        "maxItems", "uniqueItems", "oneOf",
    }
)


class SubsetViolation(Exception):
    pass


def is_number(value):
    return isinstance(value, (int, float)) and not isinstance(value, bool)


TYPE_CHECKS = {
    "null": lambda value: value is None,
    "boolean": lambda value: isinstance(value, bool),
    "integer": lambda value: isinstance(value, int) and not isinstance(value, bool),
    "number": is_number,
    "string": lambda value: isinstance(value, str),
    "array": lambda value: isinstance(value, list),
    "object": lambda value: isinstance(value, dict),
}


def matches_type(value, type_name):
    if type_name not in TYPE_CHECKS:
        raise SubsetViolation(f"unsupported type '{type_name}'")
    return TYPE_CHECKS[type_name](value)


def resolve_reference(root, reference):
    if not reference.startswith("#/"):
        raise SubsetViolation(f"unsupported reference '{reference}'")
    node = root
    for part in reference[2:].split("/"):
        node = node[part]
    return node


def check_subset(schema, location="$"):
    if not isinstance(schema, dict):
        raise SubsetViolation(f"{location}: schema must be an object")
    for keyword in schema:
        if keyword not in SUPPORTED_KEYWORDS:
            raise SubsetViolation(f"{location}: unsupported keyword '{keyword}'")
    for name, child in schema.get("properties", {}).items():
        check_subset(child, f"{location}/properties/{name}")
    for name, child in schema.get("$defs", {}).items():
        check_subset(child, f"{location}/$defs/{name}")
    if "items" in schema:
        check_subset(schema["items"], f"{location}/items")
    for index, child in enumerate(schema.get("oneOf", [])):
        check_subset(child, f"{location}/oneOf/{index}")


def validate(instance, schema, root, location="$"):
    problems = []
    if "$ref" in schema:
        problems.extend(validate(instance, resolve_reference(root, schema["$ref"]), root, location))
    if "const" in schema and instance != schema["const"]:
        problems.append(f"{location}: expected constant {schema['const']!r}")
    if "enum" in schema and instance not in schema["enum"]:
        problems.append(f"{location}: {instance!r} is not an allowed value")
    if "type" in schema:
        allowed = schema["type"] if isinstance(schema["type"], list) else [schema["type"]]
        if not any(matches_type(instance, name) for name in allowed):
            problems.append(f"{location}: expected type {allowed}")
            return problems
    if isinstance(instance, str):
        if "minLength" in schema and len(instance) < schema["minLength"]:
            problems.append(f"{location}: shorter than {schema['minLength']}")
        if "maxLength" in schema and len(instance) > schema["maxLength"]:
            problems.append(f"{location}: longer than {schema['maxLength']}")
        if "pattern" in schema and re.search(schema["pattern"], instance) is None:
            problems.append(f"{location}: does not match {schema['pattern']}")
    if is_number(instance):
        if "minimum" in schema and instance < schema["minimum"]:
            problems.append(f"{location}: {instance} is below {schema['minimum']}")
        if "maximum" in schema and instance > schema["maximum"]:
            problems.append(f"{location}: {instance} is above {schema['maximum']}")
        if "exclusiveMinimum" in schema and instance <= schema["exclusiveMinimum"]:
            problems.append(f"{location}: {instance} is not above {schema['exclusiveMinimum']}")
        if "exclusiveMaximum" in schema and instance >= schema["exclusiveMaximum"]:
            problems.append(f"{location}: {instance} is not below {schema['exclusiveMaximum']}")
    if isinstance(instance, list):
        if "minItems" in schema and len(instance) < schema["minItems"]:
            problems.append(f"{location}: fewer than {schema['minItems']} items")
        if "maxItems" in schema and len(instance) > schema["maxItems"]:
            problems.append(f"{location}: more than {schema['maxItems']} items")
        if schema.get("uniqueItems"):
            encoded = [json.dumps(item, sort_keys=True) for item in instance]
            if len(set(encoded)) != len(encoded):
                problems.append(f"{location}: items are not unique")
        if "items" in schema:
            for index, item in enumerate(instance):
                problems.extend(validate(item, schema["items"], root, f"{location}[{index}]"))
    if isinstance(instance, dict):
        for name in schema.get("required", []):
            if name not in instance:
                problems.append(f"{location}: missing required property '{name}'")
        properties = schema.get("properties", {})
        for name, value in instance.items():
            if name in properties:
                problems.extend(validate(value, properties[name], root, f"{location}.{name}"))
            elif schema.get("additionalProperties") is False:
                problems.append(f"{location}: unexpected property '{name}'")
    if "oneOf" in schema:
        matched = sum(
            1 for option in schema["oneOf"] if not validate(instance, option, root, location)
        )
        if matched != 1:
            problems.append(f"{location}: {matched} oneOf branches matched, expected exactly one")
    return problems


def apply_operation(document, operation):
    parent_path, _, key = operation["path"].rpartition("/")
    parent = document
    for part in filter(None, parent_path.split("/")):
        parent = parent[part]
    if operation["op"] == "set":
        parent[key] = operation["value"]
    elif operation["op"] == "remove":
        parent.pop(key, None)
    else:
        raise ValueError(f"unknown operation '{operation['op']}'")


def keyword_refusal_is_enforced():
    try:
        check_subset({"type": "string", "bogus": 1})
    except SubsetViolation:
        return True
    return False


def self_test_results():
    return [
        ("integer accepts whole numbers", validate(1, {"type": "integer"}, {}) == []),
        ("integer rejects booleans", validate(True, {"type": "integer"}, {}) != []),
        ("integer rejects fractions", validate(1.5, {"type": "integer"}, {}) != []),
        ("maximum is enforced", validate(1.5, {"type": "number", "maximum": 1}, {}) != []),
        ("pattern is enforced", validate("", {"type": "string", "pattern": "\\S"}, {}) != []),
        (
            "nullable union skips numeric bounds",
            validate(None, {"type": ["number", "null"], "minimum": 0}, {}) == [],
        ),
        (
            "uniqueItems is enforced",
            validate([1, 1], {"type": "array", "uniqueItems": True}, {}) != [],
        ),
        (
            "additionalProperties false is enforced",
            validate(
                {"a": 1, "b": 2},
                {"type": "object", "properties": {"a": {"type": "integer"}}, "additionalProperties": False},
                {},
            )
            != [],
        ),
        (
            "oneOf accepts exactly one match",
            validate({"a": 1}, {"oneOf": [{"required": ["a"]}, {"required": ["b"]}]}, {}) == [],
        ),
        (
            "oneOf rejects two matches",
            validate({"a": 1}, {"oneOf": [{"required": ["a"]}, {"required": ["a"]}]}, {}) != [],
        ),
        ("unsupported keywords are refused", keyword_refusal_is_enforced()),
    ]


def load_json(path):
    with path.open(encoding="utf-8") as handle:
        return json.load(handle)


def main():
    failures = []

    for label, passed in self_test_results():
        print(f"SELFTEST {'PASS' if passed else 'FAIL'} {label}")
        if not passed:
            failures.append(f"selftest: {label}")

    schemas = {}
    for contract in CONTRACTS:
        schema = load_json(SCHEMA_DIR / f"{contract}.schema.json")
        check_subset(schema)
        schemas[contract] = schema
    print(f"SUBSET PASS schemas={len(schemas)} keywords=within-supported-subset")

    for contract in CONTRACTS:
        base = load_json(BASE_DIR / f"{contract}.json")
        problems = validate(base, schemas[contract], schemas[contract])
        if problems:
            failures.append(f"base {contract}")
        print(f"BASE {'PASS' if not problems else 'FAIL'} {contract} {'; '.join(problems)}".rstrip())

    digest_matches = (
        hashlib.sha256(b"").hexdigest()
        == load_json(BASE_DIR / "verification.v1.json")["artifact_sha256"]
    )
    if not digest_matches:
        failures.append("fixture digest")
    print(
        f"FIXTURE {'PASS' if digest_matches else 'FAIL'} "
        "verification digest equals sha256 of empty artifact"
    )

    cases = load_json(CASES_PATH)
    for case in cases:
        contract = case["contract"]
        expect = case["expect"]
        if expect not in EXPECTATIONS:
            raise ValueError(f"unknown expectation '{expect}' in case '{case['name']}'")
        document = load_json(BASE_DIR / f"{contract}.json")
        for operation in case["ops"]:
            apply_operation(document, operation)
        problems = validate(document, schemas[contract], schemas[contract])
        if expect == "schema":
            passed = bool(problems)
            detail = "rejected by schema" if passed else "schema accepted an invalid document"
        else:
            passed = not problems
            detail = "accepted by schema" if passed else "; ".join(problems)
        if not passed:
            failures.append(f"case {contract} {case['name']}")
        print(
            f"CASE {'PASS' if passed else 'FAIL'} {contract} {case['name']} "
            f"expect={expect} {detail}"
        )

    for contract in CONTRACTS:
        counts = {
            expect: sum(1 for c in cases if c["contract"] == contract and c["expect"] == expect)
            for expect in ("valid", "schema", "semantic")
        }
        covered = counts["valid"] >= 1 and counts["schema"] >= 1
        if not covered:
            failures.append(f"coverage {contract}")
        print(
            f"COVERAGE {'PASS' if covered else 'FAIL'} {contract} "
            f"valid={counts['valid']} schema={counts['schema']} semantic={counts['semantic']}"
        )

    print(
        f"SUMMARY contracts={len(CONTRACTS)} cases={len(cases)} "
        f"failures={len(failures)}"
    )
    for item in failures:
        print(f"FAILURE {item}")
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
