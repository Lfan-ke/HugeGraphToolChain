# Licensed to the Apache Software Foundation (ASF) under one or more
# contributor license agreements.  See the NOTICE file distributed with
# this work for additional information regarding copyright ownership.
# The ASF licenses this file to You under the Apache License, Version 2.0
# (the "License"); you may not use this file except in compliance with
# the License.  You may obtain a copy of the License at
#
#     http://www.apache.org/licenses/LICENSE-2.0
#
# Unless required by applicable law or agreed to in writing, software
# distributed under the License is distributed on an "AS IS" BASIS,
# WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
# See the License for the specific language governing permissions and
# limitations under the License.
"""Writes the dataset both loaders consume."""

import argparse
import os


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--rows", type=int, default=2000)
    parser.add_argument("--dir", default="difftest-data")
    args = parser.parse_args()

    os.makedirs(args.dir, exist_ok=True)
    with open(os.path.join(args.dir, "vertices.csv"), "w", encoding="utf-8") as handle:
        handle.write("pid,name,age\n")
        for index in range(args.rows):
            handle.write(f"p{index},n{index},{20 + index % 60}\n")

    with open(os.path.join(args.dir, "edges.csv"), "w", encoding="utf-8") as handle:
        handle.write("frm,to,weight\n")
        for index in range(args.rows):
            handle.write(f"p{index},p{(index * 37 + 11) % args.rows},0.5\n")

    print(f"{args.rows} vertices and {args.rows} edges in {args.dir}")


if __name__ == "__main__":
    main()
